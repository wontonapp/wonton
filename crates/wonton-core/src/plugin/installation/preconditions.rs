//! 安装前的占位与前置条件：同一插件、子域名、网关提供方和宿主能力。

use std::sync::Arc;

use crate::l10n;

use super::super::host_check;
use super::super::languages::Languages;
use super::super::listed::Listed;
use super::super::manager::{Entry, InstallError, PluginManager, PluginStatus, busy};
use super::super::manifest::Manifest;
use super::super::models::ProviderState;

impl PluginManager {
    /// 占位，防止同一插件并发安装，也防止两个插件映射到同一个子域名。
    pub(in crate::plugin) fn reserve(
        &self,
        listed: &Arc<Listed>,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let manifest = &listed.manifest;
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        if let Some(existing) = plugins.get(&manifest.id) {
            return Err(
                busy(&manifest.id, &existing.status, langs).unwrap_or_else(|| {
                    InstallError::Conflict(l10n::text(
                        langs,
                        "plugin-install-conflict-already-installed",
                        &[("id", manifest.id.to_string().into())],
                    ))
                }),
            );
        }
        self.check_proxy_provider(manifest, &plugins, langs)?;
        self.check_matrix_rtc_provider(manifest, &plugins, langs)?;
        let slug = manifest.id.slug();
        if let Some(other) = plugins.keys().find(|id| id.slug() == slug) {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-slug",
                &[
                    ("id", manifest.id.to_string().into()),
                    ("other", other.to_string().into()),
                ],
            )));
        }
        self.failed_installs
            .write()
            .expect("安装结果锁中毒")
            .remove(&manifest.id);
        plugins.insert(
            manifest.id.clone(),
            Entry::new(listed.clone(), PluginStatus::Installing, None),
        );
        drop(plugins);
        self.forget_bot_sync(&manifest.id);
        self.changed();
        Ok(())
    }

    pub(in crate::plugin) async fn check_requirements(
        &self,
        manifest: &Manifest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        {
            let plugins = self.plugins.read().expect("插件表锁中毒");
            self.check_proxy_provider(manifest, &plugins, langs)?;
            self.check_matrix_rtc_provider(manifest, &plugins, langs)?;
        }
        let provides_models = manifest
            .provides
            .as_ref()
            .is_some_and(|p| p.models.is_some());
        let existing = match self.models_provider() {
            ProviderState::Absent => None,
            ProviderState::NotReady(id) => Some(id),
            ProviderState::Ready(route) => Some(route.id),
        };
        if provides_models && let Some(id) = existing.filter(|id| *id != manifest.id) {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-models-gateway",
                &[("id", id.to_string().into())],
            )));
        }
        let info = self.engine.host_info().await?;
        let facts = self.facts_from(Ok(info), langs).await;
        host_check::refusal(manifest, &facts, langs).map_or(Ok(()), Err)
    }
}
