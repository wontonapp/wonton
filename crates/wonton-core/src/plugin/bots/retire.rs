//! 吊销 Bot 的设备、卸载时停用账号和删记录。

use super::super::manager::{BotReport, InstallError, PluginManager};
use super::super::manifest::PluginId;
use super::store::{BotEntry, PluginBots};
use crate::matrix::ProvisionedBot;

impl PluginManager {
    /// 安装失败回滚：吊销这次登录的设备，账号和主房间留给下次安装。
    pub(in crate::plugin) async fn revoke_bot_device(
        &self,
        id: &PluginId,
        provisioned: &ProvisionedBot,
    ) -> Result<(), String> {
        let matrix = self.matrix().map_err(|e| e.to_string())?;
        matrix
            .delete_device(&provisioned.account.user_id, &provisioned.device_id)
            .await
            .map_err(|e| e.to_string())?;
        // 记录里按账号找这台设备：调用方（如头像初始化失败）手里只有 ProvisionedBot。
        let mut plugin_bots = self.store.bots().load(id).map_err(|e| e.to_string())?;
        if let Some(entry) = plugin_bots
            .bots
            .values_mut()
            .find(|entry| entry.account.user_id == provisioned.account.user_id)
        {
            entry.device_id = None;
            self.store
                .bots()
                .save(id, &plugin_bots)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// 卸载：吊销所有 Bot 的设备；删除数据时再停用账号（不可恢复）、删掉记录。
    pub(in crate::plugin) async fn deactivate_bots(
        &self,
        id: &PluginId,
        purge: bool,
    ) -> Result<Vec<BotReport>, InstallError> {
        let store = self.store.bots();
        let plugin_bots = store.load(id)?;
        if plugin_bots.bots.is_empty() {
            return Ok(Vec::new());
        }
        let matrix = self.matrix()?;
        let mut reports = Vec::new();
        for entry in plugin_bots.bots.values() {
            let user = &entry.account.user_id;
            let devices = matrix.devices(user).await?;
            for device in &devices {
                matrix.delete_device(user, device).await?;
            }
            if purge {
                matrix.deactivate(user).await?;
            }
            reports.push(BotReport {
                user_id: user.clone(),
                devices_removed: devices.len(),
                deactivated: purge,
            });
        }
        if purge {
            store.remove(id)?;
        } else {
            let kept = plugin_bots
                .bots
                .into_iter()
                .map(|(bot, entry)| {
                    (
                        bot,
                        BotEntry {
                            device_id: None,
                            ..entry
                        },
                    )
                })
                .collect();
            store.save(id, &PluginBots { bots: kept })?;
        }
        Ok(reports)
    }
}
