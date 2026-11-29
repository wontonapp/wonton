use std::sync::Arc;

use super::super::languages::Languages;
use super::super::manager::{InstallError, PluginManager, detached};
use super::super::manifest::{Permission, PluginId};
use super::super::package::PluginPackage;
use super::prepare::{UpgradeSwitches, upgrade_values};
use wonton_protocol::UpgradeRequest;

impl PluginManager {
    /// 按预览给的摘要升级。升级本身在独立的任务里执行，请求断开了也照样做完。
    pub async fn upgrade_source(
        self: &Arc<Self>,
        id: &PluginId,
        request: &UpgradeRequest,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let granted = super::super::store::parse_permissions(&request.grant)
            .map_err(|e| InstallError::Invalid(e.to_string()))?;
        let requested = super::super::store::parse_enabled(
            &request.enabled_permissions,
            super::super::store::OpenedBy::Owner,
            super::super::manager::now_secs(),
        )
        .map_err(|e| InstallError::Invalid(e.to_string()))?;
        let record = self.upgradable_record(id, langs)?;
        let package = match &request.source {
            Some(source) => {
                let package = self.fetch_source(source).await?;
                Self::check_same_plugin(&package, &record, langs)?;
                package
            }
            None => self.latest_package(&record).await?,
        };
        let digest = package.digest();
        if digest != request.digest {
            return Err(InstallError::Changed(crate::l10n::text(
                langs,
                "plugin-settings-upgrade-changed",
                &[("id", id.as_str().into()), ("digest", digest.into())],
            )));
        }
        self.check_capability_removal(id, Some(&package.manifest), langs)?;
        self.validate_connect_plugins(&package.manifest, &request.connect_plugins, langs)?;
        let filled = self.store.secrets().load(id).ok().flatten();
        self.store_input_values(&package.manifest, &request.secrets, filled.as_ref(), langs)?;
        let settings = upgrade_values(&package, &record, &request.settings, langs)?;
        self.upgrade_detached(
            package,
            granted,
            UpgradeSwitches::Requested(requested),
            request.lan_webui,
            request.devices.clone(),
            request.connect_plugins.clone(),
            settings,
        )
        .await?;
        self.staged.remove(&digest);
        Ok(())
    }

    /// 升到上传的插件包（开发时用，Agent 的更新也走这里）。开关开着的继续开着，`lan_webui` 时打开。
    /// `switches` 给请求带上的可选项全集，或者 [`UpgradeSwitches::Kept`] 沿用执行时记录里的开关。
    #[allow(clippy::too_many_arguments)] // 装插件要的几样各管各的来源，打包反而看不清哪来的。
    pub async fn upgrade_upload(
        self: &Arc<Self>,
        id: &PluginId,
        package: PluginPackage,
        granted: Vec<Permission>,
        switches: impl Into<UpgradeSwitches>,
        lan_webui: bool,
        devices: &[String],
        given: &wonton_protocol::SettingValues,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        let record = self.upgradable_record(id, langs)?;
        Self::check_same_plugin(&package, &record, langs)?;
        let settings = upgrade_values(&package, &record, given, langs)?;
        self.upgrade_detached(
            package,
            granted,
            switches.into(),
            lan_webui || record.lan_webui,
            devices.to_vec(),
            Vec::new(),
            settings,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)] // 和 upgrade_upload 一样，几样各管各的来源。
    async fn upgrade_detached(
        self: &Arc<Self>,
        package: PluginPackage,
        granted: Vec<Permission>,
        switches: UpgradeSwitches,
        lan_webui: bool,
        devices: Vec<String>,
        connect_plugins: Vec<String>,
        settings: super::super::settings::Values,
    ) -> Result<(), InstallError> {
        let this = Arc::clone(self);
        detached(async move {
            this.upgrade_checked(
                package,
                &granted,
                &switches,
                lan_webui,
                &devices,
                &connect_plugins,
                settings,
            )
            .await
        })
        .await
    }
}
