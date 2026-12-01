//! 断开之后恢复受影响的使用方：补回普通 Bot 的回退连接、重建依赖。

use std::collections::BTreeSet;

use super::super::{
    InstallError, Languages, Manifest, PluginManager, chosen, connection, declarations, high,
};
use super::{BotRemovalRecovery, ConsumerRecovery};

impl PluginManager {
    /// 调用方持有 dependencies.changing，不持有 bot_allocation。
    pub(in crate::plugin) async fn recover_capability_bot_consumers(
        &self,
        recovery: BotRemovalRecovery,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let mut recovered = BTreeSet::new();
        let mut failure: Option<InstallError> = None;
        for ConsumerRecovery {
            consumer,
            bot: consumer_bot,
            manifest,
            vars,
            was_connected,
        } in recovery.0
        {
            let mut prepared = Ok(());
            if recovered.insert(consumer) {
                prepared = self.recover_ordinary_bot_fallbacks(&manifest, langs).await;
            }
            if let Some(consumer_bot) = &consumer_bot {
                prepared = combine(
                    prepared,
                    self.prepare_bot_dependencies(&manifest, consumer_bot, langs, None)
                        .await,
                    langs,
                );
            }
            let changed =
                vars != self.dependency_vars(&manifest, consumer_bot.as_deref())? || was_connected;
            let rebuilt = if changed {
                match consumer_bot.as_deref() {
                    Some(consumer_bot) => {
                        self.rebuild_capability_bot(&manifest.id, consumer_bot, langs)
                            .await
                    }
                    None => self.rebuild_capability_consumer(&manifest.id, langs).await,
                }
            } else {
                Ok(())
            };
            if let Err(error) = combine(prepared, rebuilt, langs) {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        self.changed();
        failure.map_or(Ok(()), Err)
    }

    async fn recover_ordinary_bot_fallbacks(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        for capability in declarations(manifest) {
            let state = self.dependencies.load()?;
            let Some(provider) = chosen(&state, &providers, &manifest.id, capability, None) else {
                continue;
            };
            if high(&provider.listed.manifest, capability)
                || connection(&state, &manifest.id, &provider.id, capability, None)
                    .is_some_and(|c| c.ready && c.problem.is_none())
            {
                continue;
            }
            if let Err(error) = self
                .connect_capability(&manifest.id, provider, capability, langs, None)
                .await
                && (manifest.requires.contains(capability)
                    || matches!(error, InstallError::Storage(_)))
            {
                return Err(error);
            }
        }
        Ok(())
    }
}

fn combine(
    first: Result<(), InstallError>,
    second: Result<(), InstallError>,
    langs: &Languages,
) -> Result<(), InstallError> {
    match (first, second) {
        (Err(error), Err(cleanup)) => Err(error.with_note(langs, &cleanup.to_string())),
        (Err(error), _) | (_, Err(error)) => Err(error),
        (Ok(()), Ok(())) => Ok(()),
    }
}
