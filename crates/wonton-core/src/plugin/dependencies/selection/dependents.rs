//! 谁依赖这个提供方，以及移除它之前是否有人被卡住。

use super::super::{
    InstallError, Languages, Manifest, PluginId, PluginManager, chosen, connection, generic, high,
    service,
};

impl PluginManager {
    pub(in crate::plugin) fn capability_dependents(
        &self,
        provider: &PluginId,
        replacement: Option<&Manifest>,
        langs: &Languages,
    ) -> Result<Vec<wonton_protocol::CapabilityProviderRef>, InstallError> {
        let state = self.dependencies.load()?;
        let providers = self.capability_providers();
        let mut dependents = Vec::new();
        for consumer in self.capability_consumers() {
            let blocked = consumer
                .manifest
                .requires
                .iter()
                .filter(|c| generic(c))
                .any(|capability| {
                    chosen(&state, &providers, &consumer.manifest.id, capability, None)
                        .is_some_and(|p| p.id == *provider)
                        && !replacement.is_some_and(|m| service(m, capability).is_some())
                        && !providers.iter().any(|p| {
                            p.id != *provider
                                // 自己提供不算替代：requires 要的是别的插件（ADR-0061 第 9 节）。
                                && p.id != consumer.manifest.id
                                && service(&p.listed.manifest, capability).is_some()
                                && (replacement.is_none()
                                    || !high(&p.listed.manifest, capability)
                                    || connection(&state, &consumer.manifest.id, &p.id, capability, None)
                                        .is_some())
                        })
                });
            if blocked {
                dependents.push(wonton_protocol::CapabilityProviderRef {
                    id: consumer.manifest.id.to_string(),
                    title: langs.pick_owned(&consumer.manifest.title),
                    high_privilege: false,
                });
            }
        }
        Ok(dependents)
    }

    pub(in crate::plugin) fn check_capability_removal(
        &self,
        id: &PluginId,
        replacement: Option<&Manifest>,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let plugins = self.capability_dependents(id, replacement, langs)?;
        if plugins.is_empty() {
            return Ok(());
        }
        let titles: Vec<_> = plugins.iter().map(|p| p.title.as_str()).collect();
        Err(InstallError::InUse {
            message: crate::l10n::text(
                langs,
                "plugin-capability-in-use",
                &[("plugins", crate::l10n::list(langs, &titles).into())],
            ),
            plugins,
        })
    }
}
