//! 名单变了以后按新名单重建一个 Bot 的容器，沿用设备和令牌。

use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::PluginId;
use super::super::upgrade::installed_package;

impl PluginManager {
    /// 名单变了（家人加入、联系人批了）：重建这个 Bot 的服务，沿用设备和令牌。
    pub(in crate::plugin) async fn rebuild_bot(
        &self,
        plugin: &PluginId,
        bot: &str,
    ) -> Result<(), InstallError> {
        let record = self
            .store
            .load(plugin)?
            .ok_or_else(|| InstallError::NotInstalled(plugin.to_string()))?;
        let langs = self.owner_languages();
        let package = installed_package(&record, &langs)?;
        if package.manifest.bots.is_none() {
            return self.rebuild_capability_consumer(plugin, &langs).await;
        }
        let lan = self.lan_grant(&package, record.lan_webui, &langs).await?;
        let base = self.rebuild_context(&package, &record, lan, None).await?;
        let entry = self
            .store
            .bots()
            .entry(plugin, bot)?
            .ok_or_else(|| InstallError::NotFound(format!("插件 {plugin} 没有 Bot {bot}")))?;
        let runtime = self
            .bot_runtime_read_back(&package, &base, bot, &entry, &langs)
            .await?;
        self.replace_bot_containers(&package, &record, bot, runtime)
            .await
    }
}
