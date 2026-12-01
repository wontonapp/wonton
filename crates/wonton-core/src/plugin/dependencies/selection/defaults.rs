//! 设置能力的默认提供方，并给会自动继承默认的使用方和 Bot 建起连接。

use wonton_protocol::BotRef;

use super::super::binding::consumer_key;
use super::super::{
    Connection, InstallError, Languages, Manifest, PluginId, PluginManager, Provider, State,
    chosen, connection_to, declarations, high, service,
};

impl PluginManager {
    pub async fn set_capability_default(
        &self,
        capability: &str,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let _changing = self.dependencies.changing.lock().await;
        let providers = self.capability_providers();
        let provider = providers
            .iter()
            .find(|p| p.id == *id && service(&p.listed.manifest, capability).is_some())
            .ok_or_else(|| InstallError::Invalid(self.capability_missing(capability, langs)))?;
        let before = self.dependencies.load()?;
        let consumers = self.capability_consumers();
        let mut affected = Vec::with_capacity(consumers.len());
        let mut pending = Vec::new();
        for consumer in consumers {
            // ADR-0061 第 9 节：提供方自己不能连到自己。
            if consumer.manifest.id == *id
                || !declarations(&consumer.manifest).any(|c| c == capability)
                || before
                    .selected
                    .get(consumer.manifest.id.as_str())
                    .is_some_and(|s| s.contains_key(capability))
            {
                continue;
            }
            let bots = self.default_inheriting_bots(
                &consumer.manifest,
                capability,
                &before,
                &providers,
                high(&provider.listed.manifest, capability),
                langs,
            )?;
            for bot in std::iter::once(None).chain(bots.iter().map(Some)) {
                if let Some(connection) = self.pending_default_connection(
                    &before,
                    &consumer.manifest.id,
                    capability,
                    id,
                    bot,
                    langs,
                )? {
                    pending.push(connection);
                }
            }
            affected.push((consumer, bots));
        }
        self.dependencies.change(|state| {
            state.defaults.insert(capability.to_owned(), id.to_string());
            state.connections.extend(pending);
        })?;
        let mut failure: Option<InstallError> = None;
        for (consumer, bots) in affected {
            let result = self
                .connect_default_consumer(&consumer.manifest, capability, provider, bots, langs)
                .await;
            if let Err(error) = result {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        self.changed();
        failure.map_or(Ok(()), Err)
    }

    fn pending_default_connection(
        &self,
        state: &State,
        consumer: &PluginId,
        capability: &str,
        provider: &PluginId,
        bot: Option<&BotRef>,
        langs: &Languages,
    ) -> Result<Option<Connection>, InstallError> {
        let target =
            self.capability_target_bot(state, consumer, provider, capability, bot, langs)?;
        let target_name = target.as_ref().map(|bot| bot.bot.as_str());
        Ok(
            connection_to(state, consumer, provider, capability, bot, target_name)
                .is_none()
                .then(|| {
                    Connection::pending(
                        consumer.as_str(),
                        bot.map(|bot| bot.bot.as_str()),
                        provider.as_str(),
                        target_name,
                        capability,
                    )
                }),
        )
    }

    fn default_inheriting_bots(
        &self,
        manifest: &Manifest,
        capability: &str,
        before: &State,
        providers: &[Provider],
        high_provider: bool,
        langs: &Languages,
    ) -> Result<Vec<BotRef>, InstallError> {
        let mut affected = Vec::new();
        for bot in self.active_capability_bots(&manifest.id)? {
            if before
                .selected
                .get(&consumer_key(manifest.id.as_str(), &bot.bot))
                .is_some_and(|choices| choices.contains_key(capability))
            {
                continue;
            }
            if high_provider {
                let Some(previous) =
                    chosen(before, providers, &manifest.id, capability, Some(&bot))
                else {
                    continue;
                };
                if !before.connections.iter().any(|c| {
                    c.consumer == manifest.id.as_str()
                        && c.consumer_bot.as_deref() == Some(&bot.bot)
                        && c.provider == previous.id.as_str()
                        && c.capability == capability
                }) {
                    continue;
                }
                let target = match self.capability_target_bot(
                    before,
                    &manifest.id,
                    &previous.id,
                    capability,
                    Some(&bot),
                    langs,
                ) {
                    Ok(target) => target,
                    Err(InstallError::UpstreamUnavailable(_)) => continue,
                    Err(error) => return Err(error),
                };
                if connection_to(
                    before,
                    &manifest.id,
                    &previous.id,
                    capability,
                    Some(&bot),
                    target.as_ref().map(|target| target.bot.as_str()),
                )
                .is_none()
                {
                    continue;
                }
            }
            affected.push(bot);
        }
        Ok(affected)
    }

    async fn connect_default_consumer(
        &self,
        manifest: &Manifest,
        capability: &str,
        provider: &Provider,
        bots: Vec<BotRef>,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let mut connected = self
            .connect_capability(&manifest.id, provider, capability, langs, None)
            .await;
        for bot in bots {
            if let Err(error) = self
                .connect_capability(&manifest.id, provider, capability, langs, Some(&bot))
                .await
            {
                connected = Err(match connected {
                    Err(previous) => previous.with_note(langs, &error.to_string()),
                    Ok(()) => error,
                });
            }
        }
        let rebuilt = self.rebuild_capability_consumer(&manifest.id, langs).await;
        match (connected, rebuilt) {
            (Err(error), Err(cleanup)) => Err(error.with_note(langs, &cleanup.to_string())),
            (Err(error), _) | (_, Err(error)) => Err(error),
            (Ok(()), Ok(())) => Ok(()),
        }
    }
}
