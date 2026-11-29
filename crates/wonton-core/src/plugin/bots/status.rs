//! 核对 Bot 还健康：设备还在，经核心的同步没停。

use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Manifest, PluginId};
use super::access::is_bot;

impl PluginManager {
    /// 核心重启后核对 Bot：每个插件拿着的令牌对应的设备还在。被吊销了就如实报异常，重装才能重新签发。
    pub(in crate::plugin) async fn check_bot(
        &self,
        manifest: &Manifest,
    ) -> Result<(), InstallError> {
        if !is_bot(manifest) {
            return Ok(());
        }
        let matrix = self.matrix()?;
        let plugin_bots = self.store.bots().load(&manifest.id)?;
        for (bot, entry) in &plugin_bots.bots {
            let Some(device) = &entry.device_id else {
                return Err(InstallError::Unhealthy(crate::l10n::text(
                    &self.owner_languages(),
                    "plugin-settings-bot-device-record-missing",
                    &[("bot", bot.as_str().into())],
                )));
            };
            let user = &entry.account.user_id;
            if !matrix.devices(user).await?.contains(device) {
                return Err(InstallError::Unhealthy(crate::l10n::text(
                    &self.owner_languages(),
                    "plugin-settings-bot-device-revoked",
                    &[("user", user.as_str().into())],
                )));
            }
        }
        self.check_bot_sync(&manifest.id)
    }

    /// Bot 经核心的同步停了就报异常：容器活着、上游的健康检查也还报 connected，只有这里看得出来它收不到消息。
    pub(crate) fn check_bot_sync(&self, id: &PluginId) -> Result<(), InstallError> {
        let Some(age) = self.stalled_bot_sync(id) else {
            return Ok(());
        };
        Err(InstallError::Unhealthy(crate::l10n::text(
            &self.owner_languages(),
            "plugin-settings-bot-sync-stalled",
            &[("seconds", age.to_string().into())],
        )))
    }
}
