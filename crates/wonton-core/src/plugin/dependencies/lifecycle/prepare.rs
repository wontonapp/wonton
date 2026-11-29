use std::collections::BTreeMap;

use super::super::{
    InstallError, Languages, Manifest, PluginManager, Provider, chosen, connection, declarations,
    high, service,
};

impl PluginManager {
    pub(in crate::plugin) async fn prepare_dependencies(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        let state = self.dependencies.load()?;
        for capability in declarations(manifest) {
            let required = manifest.requires.contains(capability);
            let Some(provider) = chosen(&state, &providers, &manifest.id, capability, None) else {
                if required {
                    return Err(InstallError::Conflict(
                        self.capability_missing_other(manifest, capability, langs),
                    ));
                }
                continue;
            };
            if self.store.load(&manifest.id)?.is_some()
                && high(&provider.listed.manifest, capability)
                && connection(&state, &manifest.id, &provider.id, capability, None).is_none()
            {
                if required {
                    return Err(InstallError::Conflict(
                        self.capability_missing_other(manifest, capability, langs),
                    ));
                }
                continue;
            }
            self.prepare_capability_connection(manifest, provider, capability, langs)
                .await?;
        }
        Ok(())
    }

    pub(in crate::plugin) async fn prepare_confirmed_dependencies(
        &self,
        manifest: &Manifest,
        targets: &BTreeMap<String, String>,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let providers = self.capability_providers();
        for capability in declarations(manifest) {
            let Some(id) = targets.get(capability) else {
                if manifest.requires.contains(capability) {
                    return Err(InstallError::Conflict(
                        self.capability_missing_other(manifest, capability, langs),
                    ));
                }
                continue;
            };
            let provider = providers
                .iter()
                .find(|provider| {
                    provider.id.as_str() == id
                        && service(&provider.listed.manifest, capability).is_some()
                })
                .ok_or_else(|| {
                    InstallError::Conflict(self.capability_missing(capability, langs))
                })?;
            self.prepare_capability_connection(manifest, provider, capability, langs)
                .await?;
            self.dependencies.change(|state| {
                if chosen(state, &providers, &manifest.id, capability, None)
                    .is_none_or(|selected| selected.id != provider.id)
                {
                    state
                        .selected
                        .entry(manifest.id.to_string())
                        .or_default()
                        .insert(
                            capability.clone(),
                            super::super::binding::Binding::Plugin(id.clone()),
                        );
                }
            })?;
        }
        Ok(())
    }

    async fn prepare_capability_connection(
        &self,
        manifest: &Manifest,
        provider: &Provider,
        capability: &str,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        match self
            .connect_capability(&manifest.id, provider, capability, langs, None)
            .await
        {
            Err(error)
                if manifest
                    .requires
                    .iter()
                    .any(|required| required == capability)
                    || matches!(error, InstallError::Storage(_)) =>
            {
                Err(error)
            }
            // Optional connection failures remain in the durable record and detail hints.
            _ => Ok(()),
        }
    }
}
