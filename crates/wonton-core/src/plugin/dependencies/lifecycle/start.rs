use std::collections::{BTreeMap, BTreeSet};

use super::super::{
    InstallError, Languages, Manifest, PluginManager, PluginStatus, Provider, chosen, service,
};

impl PluginManager {
    pub(in crate::plugin) async fn start_dependency_providers(
        &self,
        manifest: &Manifest,
        langs: &Languages,
        manual: bool,
    ) -> Result<(), InstallError> {
        let mut providers = self.capability_providers();
        let state = self.dependencies.load()?;
        let bots = self.active_capability_bots(&manifest.id)?;
        let mut checked = BTreeMap::<usize, (bool, BTreeSet<&str>)>::new();
        for capability in manifest
            .requires
            .iter()
            .filter(|c| super::super::generic(c))
        {
            for bot in std::iter::once(None).chain(bots.iter().map(Some)) {
                let provider = chosen(&state, &providers, &manifest.id, capability, bot)
                    .ok_or_else(|| {
                        InstallError::Conflict(
                            self.capability_missing_other(manifest, capability, langs),
                        )
                    })?;
                if self
                    .capability_dependency_connection(
                        &state,
                        &manifest.id,
                        provider,
                        capability,
                        bot,
                        langs,
                    )?
                    .is_none()
                {
                    return Err(InstallError::Conflict(
                        self.capability_missing(capability, langs),
                    ));
                }
                let index = providers
                    .iter()
                    .position(|p| p.id == provider.id)
                    .expect("选中的提供方来自同一列表");
                let (started, capabilities) = checked.entry(index).or_default();
                if capabilities.insert(capability.as_str()) {
                    providers[index] = self
                        .start_required_capability_provider(
                            &providers[index],
                            capability,
                            langs,
                            manual,
                            started,
                        )
                        .await?;
                }
                let provider = &providers[index];
                let current = self.dependencies.load()?;
                if self
                    .capability_dependency_connection(
                        &current,
                        &manifest.id,
                        provider,
                        capability,
                        bot,
                        langs,
                    )?
                    .is_some_and(|c| !c.ready || c.problem.is_some())
                {
                    self.connect_capability(&manifest.id, provider, capability, langs, bot)
                        .await?;
                }
            }
        }
        Ok(())
    }

    async fn start_required_capability_provider(
        &self,
        provider: &Provider,
        capability: &str,
        langs: &Languages,
        manual: bool,
        started: &mut bool,
    ) -> Result<Provider, InstallError> {
        if !*started
            && !self.explicitly_stopped(&provider.id)?
            && (manual || !self.recovery_pending(&provider.id))
            && (provider.status == PluginStatus::Stopped
                || (matches!(provider.status, PluginStatus::Degraded { .. })
                    && !service(&provider.listed.manifest, capability)
                        .is_some_and(|spec| provider.serving.contains(&spec.service))))
        {
            *started = true;
            Box::pin(self.start(&provider.id)).await?;
        }
        let current = self
            .capability_providers()
            .into_iter()
            .find(|p| p.id == provider.id)
            .ok_or_else(|| InstallError::Conflict(self.capability_missing(capability, langs)))?;
        if !matches!(
            current.status,
            PluginStatus::Running | PluginStatus::Degraded { .. }
        ) || !service(&current.listed.manifest, capability)
            .is_some_and(|spec| current.serving.contains(&spec.service))
        {
            return Err(InstallError::UpstreamUnavailable(self.capability_stopped(
                &current.id,
                capability,
                langs,
            )));
        }
        Ok(current)
    }
}
