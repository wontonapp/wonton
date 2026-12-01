//! 卸载预览：列出目标插件按选择提供、卸载后没有别人再用的提供方。

use wonton_protocol::UninstallPreview;

use super::super::{
    InstallError, Languages, Manifest, PluginId, PluginManager, chosen, declarations, reference,
};

impl PluginManager {
    pub fn uninstall_preview(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<UninstallPreview, InstallError> {
        if self.failed_install(id) {
            return Ok(UninstallPreview {
                id: id.to_string(),
                unused_providers: Vec::new(),
            });
        }
        if !self.is_installed(id) {
            return Err(InstallError::not_installed(langs, id));
        }
        self.check_capability_removal(id, None, langs)?;
        let state = self.dependencies.load()?;
        let providers = self.capability_providers();
        let consumers = self.capability_consumers();
        let selected_uses = |consumer: &Manifest, provider: &PluginId| {
            declarations(consumer).any(|capability| {
                chosen(&state, &providers, &consumer.id, capability, None)
                    .is_some_and(|selected| selected.id == *provider)
            })
        };
        let target = consumers
            .iter()
            .find(|consumer| consumer.manifest.id == *id);
        let unused_providers = providers
            .iter()
            .filter(|provider| {
                target.is_some_and(|consumer| selected_uses(&consumer.manifest, &provider.id))
                    && !consumers.iter().any(|consumer| {
                        consumer.manifest.id != *id
                            && selected_uses(&consumer.manifest, &provider.id)
                    })
            })
            .map(|p| reference(p, "", langs))
            .collect();
        Ok(UninstallPreview {
            id: id.to_string(),
            unused_providers,
        })
    }
}
