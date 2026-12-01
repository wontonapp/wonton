//! 装一个不起容器的插件，和它的升级：调用方已核对过权限，写入步骤在 `publish`。

use super::super::install_storage::required_hosted;
use super::super::languages::Languages;
use super::super::lifecycle::Undo;
use super::super::listed::Listed;
use super::super::manager::{
    Entry, Health, InstallError, PluginManager, PluginStatus, PluginView, busy, now_secs,
};
use super::super::manifest::Permission;
use super::super::package::PluginPackage;
use crate::l10n;

impl PluginManager {
    /// 装一个不起容器的插件。调用方已核对过权限（`granted` 就是主人的确认）。
    pub(in crate::plugin) async fn install_containerless(
        &self,
        package: &PluginPackage,
        granted: &[Permission],
        langs: &Languages,
    ) -> Result<(PluginView, Undo), InstallError> {
        let manifest = package.manifest.clone();
        if let Some(capability) = required_hosted(&manifest)
            .into_iter()
            .find(|capability| self.hosted_provider(capability).is_none())
        {
            return Err(missing_provider(capability, langs));
        }
        let listed = Listed::new(package, now_secs(), false, false, Default::default());
        self.reserve(&listed, langs)?;
        tracing::info!(plugin = %manifest.id, runtime = manifest.runtime.as_str(), "开始安装插件");
        let undo = match self.publish(package, granted, None, langs).await {
            Ok(undo) => undo,
            Err(failed) => {
                self.installation_failed(
                    &manifest.id,
                    &failed.error,
                    wonton_protocol::InstallStage::Preparing,
                    failed.cleanup_errors.clone(),
                    None,
                    langs,
                );
                return Err(self.install_rollback_error(
                    failed.error,
                    failed.cleanup_errors,
                    langs,
                ));
            }
        };
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        let entry = running(listed);
        let view = self.view(&manifest.id, &entry);
        plugins.insert(manifest.id.clone(), entry);
        drop(plugins);
        self.changed();
        tracing::info!(plugin = %manifest.id, "插件安装完成");
        Ok((view, undo))
    }

    /// 升级不起容器的插件：新文件对换进去、记录存上才算数，失败时旧版本原样留着。
    pub(in crate::plugin) async fn upgrade_containerless(
        &self,
        package: PluginPackage,
        granted: &[Permission],
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let id = package.manifest.id.clone();
        let old = self
            .store
            .load(&id)?
            .ok_or_else(|| InstallError::not_installed(langs, &id))?;
        let before = {
            let mut plugins = self.plugins.write().expect("插件表锁中毒");
            let entry = plugins
                .get_mut(&id)
                .ok_or_else(|| InstallError::not_installed(langs, &id))?;
            if let Some(e) = busy(&id, &entry.status, langs) {
                return Err(e);
            }
            std::mem::replace(&mut entry.status, PluginStatus::Upgrading)
        };
        self.changed();
        let result = self
            .publish(&package, granted, Some(&old), langs)
            .await
            .map(|_| ())
            .map_err(|failed| {
                self.install_rollback_error(failed.error, failed.cleanup_errors, langs)
            });
        let mut plugins = self.plugins.write().expect("插件表锁中毒");
        if let Some(entry) = plugins.get_mut(&id) {
            match &result {
                Ok(()) => {
                    *entry = running(Listed::new(
                        &package,
                        old.installed_at,
                        false,
                        false,
                        Default::default(),
                    ));
                }
                Err(_) => entry.status = before,
            }
        }
        drop(plugins);
        if result.is_ok() {
            self.upgrades.forget(&id);
            tracing::info!(plugin = %id, version = %package.manifest.version, "插件升级完成");
        }
        self.changed();
        result
    }
}

pub(super) fn running(listed: std::sync::Arc<Listed>) -> Entry {
    let mut entry = Entry::new(listed, PluginStatus::Running, None);
    entry.health = Some(Health::Healthy);
    entry
}

fn missing_provider(capability: &str, langs: &Languages) -> InstallError {
    InstallError::Conflict(l10n::text(
        langs,
        "plugin-hosted-provider-missing",
        &[("capability", capability.into())],
    ))
}
