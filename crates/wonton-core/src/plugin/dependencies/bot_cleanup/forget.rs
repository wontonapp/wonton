//! 记下受影响使用方的快照，断开指向被移除 Bot 的连接并清掉选择。

use std::collections::BTreeSet;

use super::super::binding::{Binding, consumer_key};
use super::super::{
    Connection, InstallError, Languages, PluginId, PluginManager, Provider, State, high,
};
use super::{BotRemovalRecovery, BotRemovalReplacement, BotRemovalReplacements, ConsumerRecovery};
use crate::plugin::upgrade::installed_package;

impl PluginManager {
    /// 调用方持有 dependencies.changing 和 bot_allocation。
    pub(in crate::plugin) async fn forget_capability_bot(
        &self,
        plugin: &PluginId,
        bot: &str,
        replacements: BotRemovalReplacements,
        langs: &Languages,
    ) -> Result<(Result<(), InstallError>, BotRemovalRecovery), InstallError> {
        let before = self.dependencies.load()?;
        let mut affected = self.capability_bot_removal_scopes(&before, plugin, bot)?;
        for replacement in &replacements.0 {
            affected.insert((
                replacement.connection.consumer.clone(),
                replacement.connection.consumer_bot.clone(),
            ));
        }
        let mut snapshots = Vec::with_capacity(affected.len());
        for (consumer, consumer_bot) in affected {
            let id =
                PluginId::parse(&consumer).map_err(|e| InstallError::Storage(e.to_string()))?;
            let Some(record) = self.store.load(&id)? else {
                continue;
            };
            let manifest = installed_package(&record, langs)?.manifest;
            let vars = self.dependency_vars(&manifest, consumer_bot.as_deref())?;
            let was_connected = before.connections.iter().any(|c| {
                c.consumer == manifest.id.as_str()
                    && c.consumer_bot.as_deref() == consumer_bot.as_deref()
                    && c.provider == plugin.as_str()
                    && c.provider_bot.as_deref() == Some(bot)
                    && (c.ready || c.rebuild)
            });
            snapshots.push(ConsumerRecovery {
                consumer,
                bot: consumer_bot,
                manifest,
                vars,
                was_connected,
            });
        }
        let result = self
            .disconnect_capability_bot(&before, plugin, bot, replacements, langs)
            .await;
        Ok((result, BotRemovalRecovery(snapshots)))
    }

    async fn disconnect_capability_bot(
        &self,
        before: &State,
        plugin: &PluginId,
        bot: &str,
        replacements: BotRemovalReplacements,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        let invalidated = invalidated_bot_connections(before, &providers, plugin, bot);
        let removing =
            |c: &Connection| removing_bot_connection(c, plugin, bot, &invalidated, &replacements);
        self.dependencies.change(|state| {
            for c in state.connections.iter_mut().filter(|c| removing(c)) {
                if c.consumer != plugin.as_str() || c.consumer_bot.as_deref() != Some(bot) {
                    // 退休后变量已经为空；显式重试仍须保留首次断开前的重建需求。
                    c.rebuild |= c.ready;
                }
                c.ready = false;
                c.problem = Some(self.capability_stopped(plugin, &c.capability, langs));
            }
        })?;
        for c in before.connections.iter().filter(|c| removing(c)) {
            self.revoke_capability_bot_connection(c, &providers, langs)
                .await?;
        }
        self.dependencies.change(|state| {
            state
                .connections
                .retain(|c| !removing_bot_connection(c, plugin, bot, &invalidated, &replacements));
            state.selected.remove(&consumer_key(plugin.as_str(), bot));
            for choices in state.selected.values_mut() {
                choices.retain(|_, binding| !targets_bot(binding, plugin, bot));
            }
            state.selected.retain(|_, choices| !choices.is_empty());
            for BotRemovalReplacement { connection, .. } in replacements.0 {
                state.select(
                    &connection.consumer,
                    connection.consumer_bot.as_deref(),
                    &connection.capability,
                    Some(&connection.provider),
                    connection.provider_bot.as_deref(),
                );
                if !state.connections.iter().any(|c| c.same_pair(&connection)) {
                    state.connections.push(connection);
                }
            }
        })
    }

    fn capability_bot_removal_scopes(
        &self,
        state: &State,
        plugin: &PluginId,
        bot: &str,
    ) -> Result<BTreeSet<(String, Option<String>)>, InstallError> {
        let mut affected = BTreeSet::new();
        for c in &state.connections {
            if c.provider == plugin.as_str() && c.provider_bot.as_deref() == Some(bot) {
                affected.insert((c.consumer.clone(), c.consumer_bot.clone()));
            }
        }
        for (scope, choices) in &state.selected {
            if choices
                .values()
                .any(|binding| targets_bot(binding, plugin, bot))
            {
                let (consumer, bot) = scope
                    .split_once('/')
                    .map_or((scope.as_str(), None), |(id, bot)| {
                        (id, Some(bot.to_owned()))
                    });
                affected.insert((consumer.to_owned(), bot));
            }
        }
        let inherited: Vec<_> = affected
            .iter()
            .filter(|(_, bot)| bot.is_none())
            .cloned()
            .collect();
        for (consumer, _) in inherited {
            let id =
                PluginId::parse(&consumer).map_err(|e| InstallError::Storage(e.to_string()))?;
            for name in self.store.bots().load(&id)?.bots.keys() {
                if self.store.bots().retired(&id, name)?.is_none() {
                    affected.insert((consumer.clone(), Some(name.clone())));
                }
            }
        }
        affected.remove(&(plugin.to_string(), Some(bot.to_owned())));
        Ok(affected)
    }
}

impl BotRemovalReplacement {
    fn preserves(&self, connection: &Connection) -> bool {
        let planned = &self.connection;
        planned.consumer == connection.consumer
            && (planned.consumer_bot == connection.consumer_bot
                || (self.borrowed_plugin_connection && connection.consumer_bot.is_none()))
            && planned.capability == connection.capability
            && planned.provider == connection.provider
            && planned.provider_bot == connection.provider_bot
    }
}

fn targets_bot(binding: &Binding, plugin: &PluginId, bot: &str) -> bool {
    binding.provider() == Some(plugin.as_str()) && binding.bot() == Some(bot)
}

fn invalidated_bot_connections(
    state: &State,
    providers: &[Provider],
    plugin: &PluginId,
    bot: &str,
) -> BTreeSet<(String, Option<String>, String)> {
    state
        .connections
        .iter()
        .filter(|c| c.provider == plugin.as_str() && c.provider_bot.as_deref() == Some(bot))
        .filter(|c| {
            providers
                .iter()
                .any(|p| p.id.as_str() == c.provider && high(&p.listed.manifest, &c.capability))
        })
        .map(|c| {
            (
                c.consumer.clone(),
                c.consumer_bot.clone(),
                c.capability.clone(),
            )
        })
        .collect()
}

fn removing_bot_connection(
    connection: &Connection,
    plugin: &PluginId,
    bot: &str,
    invalidated: &BTreeSet<(String, Option<String>, String)>,
    replacements: &BotRemovalReplacements,
) -> bool {
    (connection.consumer == plugin.as_str() && connection.consumer_bot.as_deref() == Some(bot))
        || (connection.provider == plugin.as_str()
            && connection.provider_bot.as_deref() == Some(bot))
        || (invalidated.iter().any(|(consumer, bot, capability)| {
            connection.consumer == *consumer
                && connection.consumer_bot == *bot
                && connection.capability == *capability
        }) && !replacements
            .0
            .iter()
            .any(|replacement| replacement.preserves(connection)))
}
