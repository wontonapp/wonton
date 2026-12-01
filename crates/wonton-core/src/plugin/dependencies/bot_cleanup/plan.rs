//! 移除能力 Bot 之前，为受影响的连接挑选替代提供方；挑不齐就报占用。

use wonton_protocol::CapabilityProviderRef;

use super::super::{
    Connection, InstallError, Languages, Manifest, PluginId, PluginManager, PluginStatus, Provider,
    State, chosen, generic, high, selected_binding_bot, service,
};
use super::{BotRemovalReplacement, BotRemovalReplacements};
use crate::plugin::{bot_services::bot_services, upgrade::installed_package};

impl PluginManager {
    pub(in crate::plugin) fn check_capability_bot_removal(
        &self,
        plugin: &PluginId,
        bot: &str,
        langs: &Languages,
    ) -> Result<BotRemovalReplacements, InstallError> {
        let Some(record) = self.store.load(plugin)? else {
            return Ok(BotRemovalReplacements(Vec::new()));
        };
        let bots = self.store.bots().load(plugin)?;
        if !bots.bots.contains_key(bot) {
            return Ok(BotRemovalReplacements(Vec::new()));
        }
        for other in bots.bots.keys().filter(|name| name.as_str() != bot) {
            if self.store.bots().retired(plugin, other)?.is_none() {
                return Ok(BotRemovalReplacements(Vec::new()));
            }
        }
        let package = installed_package(&record, langs)?;
        let mut replacement = package.manifest.clone();
        let bot_services = bot_services(&package.manifest);
        if let Some(provides) = replacement.provides.as_mut() {
            provides.capabilities.retain(|_, spec| {
                package.manifest.bots.is_some() && !bot_services.contains(spec.service.as_str())
            });
        }
        let state = self.dependencies.load()?;
        let providers = self.capability_providers();
        let mut replacements = Vec::new();
        let mut blocked = Vec::new();
        for consumer in self.capability_consumers() {
            match self.required_bot_replacements(
                &state,
                &providers,
                &consumer.manifest,
                (&replacement, bot),
            )? {
                Some(choices) => replacements.extend(choices),
                None => blocked.push(CapabilityProviderRef {
                    id: consumer.manifest.id.to_string(),
                    title: langs.pick_owned(&consumer.manifest.title),
                    high_privilege: false,
                }),
            }
        }
        if blocked.is_empty() {
            return Ok(BotRemovalReplacements(replacements));
        }
        let titles: Vec<_> = blocked.iter().map(|p| p.title.as_str()).collect();
        Err(InstallError::InUse {
            message: crate::l10n::text(
                langs,
                "plugin-capability-in-use",
                &[("plugins", crate::l10n::list(langs, &titles).into())],
            ),
            plugins: blocked,
        })
    }

    fn required_bot_replacements(
        &self,
        state: &State,
        providers: &[Provider],
        consumer: &Manifest,
        retiring: (&Manifest, &str),
    ) -> Result<Option<Vec<BotRemovalReplacement>>, InstallError> {
        let bots = self.active_capability_bots(&consumer.id)?;
        let mut choices = Vec::new();
        for capability in consumer.requires.iter().filter(|c| generic(c)) {
            for caller in std::iter::once(None).chain(bots.iter().map(Some)) {
                if !chosen(state, providers, &consumer.id, capability, caller)
                    .is_some_and(|provider| provider.id == retiring.0.id)
                    || (service(retiring.0, capability).is_some()
                        && selected_binding_bot(state, &consumer.id, capability, caller)
                            != Some(retiring.1))
                {
                    continue;
                }
                let Some(choice) = self.available_bot_replacement(
                    state,
                    providers,
                    &consumer.id,
                    capability,
                    caller,
                    retiring,
                )?
                else {
                    return Ok(None);
                };
                choices.push(choice);
            }
        }
        Ok(Some(choices))
    }

    fn available_bot_replacement(
        &self,
        state: &State,
        providers: &[Provider],
        consumer: &PluginId,
        capability: &str,
        caller: Option<&wonton_protocol::BotRef>,
        retiring: (&Manifest, &str),
    ) -> Result<Option<BotRemovalReplacement>, InstallError> {
        let caller_name = caller.map(|bot| bot.bot.as_str());
        for c in state.connections.iter().filter(|c| {
            c.consumer == consumer.as_str()
                && c.capability == capability
                && (c.consumer_bot.as_deref() == caller_name || c.consumer_bot.is_none())
                && c.ready
                && c.problem.is_none()
        }) {
            let Some(provider) = providers.iter().find(|p| p.id.as_str() == c.provider) else {
                continue;
            };
            if !available_replacement(provider, consumer.as_str(), capability, retiring.0)
                || (caller.is_some()
                    && c.consumer_bot.is_none()
                    && high(&provider.listed.manifest, capability))
            {
                continue;
            }
            if let Some(bot) = &c.provider_bot
                && ((provider.id == retiring.0.id && bot == retiring.1)
                    || self.capability_caller_bot(&provider.id, bot)?.is_none())
            {
                continue;
            }
            return Ok(Some(BotRemovalReplacement {
                connection: Connection::pending(
                    consumer.as_str(),
                    caller_name,
                    provider.id.as_str(),
                    c.provider_bot.as_deref(),
                    capability,
                ),
                borrowed_plugin_connection: caller.is_some() && c.consumer_bot.is_none(),
            }));
        }
        Ok(providers
            .iter()
            .find(|provider| {
                available_replacement(provider, consumer.as_str(), capability, retiring.0)
                    && !high(&provider.listed.manifest, capability)
            })
            .map(|provider| BotRemovalReplacement {
                connection: Connection::pending(
                    consumer.as_str(),
                    caller_name,
                    provider.id.as_str(),
                    None,
                    capability,
                ),
                borrowed_plugin_connection: false,
            }))
    }
}

fn available_replacement(
    provider: &Provider,
    consumer: &str,
    capability: &str,
    retiring: &Manifest,
) -> bool {
    provider.id.as_str() != consumer
        && (provider.id != retiring.id || service(retiring, capability).is_some())
        && matches!(
            provider.status,
            PluginStatus::Running | PluginStatus::Degraded { .. }
        )
        && service(&provider.listed.manifest, capability)
            .is_some_and(|spec| provider.serving.contains(&spec.service))
}
