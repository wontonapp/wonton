use std::collections::BTreeMap;

use super::super::{
    InstallError, Languages, Manifest, PluginManager, PluginStatus, Provider, State, chosen,
    connection, declarations, high, service,
};

impl PluginManager {
    pub(in crate::plugin) async fn capabilities_installed(
        &self,
        manifest: &Manifest,
        connect_plugins: &[String],
        force: bool,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        self.dependencies.change(|state| {
            if manifest
                .provides
                .as_ref()
                .is_some_and(|p| !p.capabilities.is_empty())
                && !state.providers.iter().any(|id| id == manifest.id.as_str())
            {
                state.providers.push(manifest.id.to_string());
            }
            for provider in &providers {
                if let Some(provides) = &provider.listed.manifest.provides {
                    for capability in provides.capabilities.keys() {
                        state
                            .defaults
                            .entry(capability.clone())
                            .or_insert_with(|| provider.id.to_string());
                    }
                }
            }
        })?;
        let langs = self.owner_languages();
        let mut failure: Option<InstallError> = None;
        for consumer in self.capability_consumers() {
            // 恢复包含各 Bot 的重建状态机，不能把整棵状态机叠进安装或巡检的调用栈。
            if let Err(error) = Box::pin(self.recover_capability_consumer(
                &consumer.manifest,
                manifest,
                connect_plugins,
                force,
                &langs,
            ))
            .await
            {
                failure = Some(match failure {
                    Some(previous) => error.with_note(&langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        self.changed();
        failure.map_or(Ok(()), Err)
    }

    async fn recover_capability_consumer(
        &self,
        manifest: &Manifest,
        installed: &Manifest,
        connect_plugins: &[String],
        force: bool,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        let before = self.dependencies.load()?;
        let vars_before = self.dependency_vars(manifest, None)?;
        let bots = self.store.bots().load(&manifest.id)?;
        let bot_vars_before = bots
            .bots
            .keys()
            .map(|bot| Ok((bot.clone(), self.dependency_vars(manifest, Some(bot))?)))
            .collect::<Result<BTreeMap<_, _>, InstallError>>()?;
        let mut failure: Option<InstallError> = None;
        let checked = connect_plugins.contains(&manifest.id.to_string());
        for capability in declarations(manifest) {
            if let Some(error) = self
                .recover_capability_connection(
                    manifest, installed, &providers, &before, checked, force, capability, langs,
                )
                .await
            {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        for bot in bots.bots.keys() {
            if let Err(error) = self
                .prepare_bot_dependencies(manifest, bot, langs, force.then_some(&installed.id))
                .await
            {
                failure = Some(match failure {
                    Some(previous) => error.with_note(langs, &previous.to_string()),
                    None => error,
                });
            }
        }
        let rebuilt = self
            .rebuild_changed_capability_scopes(
                manifest,
                &before,
                vars_before,
                bot_vars_before,
                langs,
            )
            .await;
        match (failure, rebuilt) {
            (Some(error), Err(cleanup)) => Err(error.with_note(langs, &cleanup.to_string())),
            (Some(error), _) | (None, Err(error)) => Err(error),
            (None, Ok(())) => Ok(()),
        }
    }
    /// 这一项能力要不要接、接哪家（ADR-0053 第 3 条）：主人勾了这家、使用方也没明确选过时钉到 `installed`。
    /// 接不上时返回错误；要不要算失败由调用方按必需和存储错误判断。
    #[allow(clippy::too_many_arguments)] // 都是恢复流程里的现成上下文，打包反而多一层。
    async fn recover_capability_connection(
        &self,
        manifest: &Manifest,
        installed: &Manifest,
        providers: &[Provider],
        before: &State,
        checked: bool,
        force: bool,
        capability: &str,
        langs: &Languages,
    ) -> Option<InstallError> {
        let chosen_provider = chosen(before, providers, &manifest.id, capability, None);
        let pinned = checked
            && before
                .selection(manifest.id.as_str(), None, capability)
                .is_none()
            && service(installed, capability).is_some();
        let provider = match (pinned, chosen_provider) {
            (true, _) => providers
                .iter()
                .find(|provider| provider.id == installed.id)
                .or(chosen_provider),
            (false, chosen_provider) => chosen_provider,
        };
        let provider = provider?;
        let pinned = pinned && provider.id == installed.id;
        let existing = connection(before, &manifest.id, &provider.id, capability, None);
        let approved = existing.is_some()
            || (provider.id == installed.id
                && (!high(&provider.listed.manifest, capability) || checked));
        if !approved
            || !matches!(
                provider.status,
                PluginStatus::Running | PluginStatus::Degraded { .. }
            )
            || !service(&provider.listed.manifest, capability)
                .is_some_and(|s| provider.serving.contains(&s.service))
            || !((force && provider.id == installed.id)
                || existing.is_none_or(|c| !c.ready || c.problem.is_some()))
        {
            return None;
        }
        match self
            .connect_capability(&manifest.id, provider, capability, langs, None)
            .await
        {
            Ok(()) if pinned => {
                // 记下选的是这家：之后路由和重建都按它走，不再回落到默认的别家。
                self.dependencies
                    .change(|state| {
                        state.select(
                            manifest.id.as_str(),
                            None,
                            capability,
                            Some(installed.id.as_str()),
                            None,
                        );
                    })
                    .err()
            }
            Err(error)
                if manifest.id != installed.id
                    || manifest
                        .requires
                        .iter()
                        .any(|required| required == capability)
                    || matches!(error, InstallError::Storage(_)) =>
            {
                Some(error)
            }
            _ => None,
        }
    }
}
