//! 删 Bot：容器、凭据、设备、收存的密钥和数据目录，别的 Bot 不动。

use std::fs;

use wonton_protocol::BotKeeper;

use super::super::bots::{BotEntry, PluginBots, check_bot_name};
use super::super::dependencies::BotRemovalRecovery;
use super::super::manager;
use super::super::manager::{BotReport, InstallError, PluginManager};
use super::super::manifest::{Manifest, PluginId, SecretSpec};
use super::super::secrets::collect_key;
use super::super::store::InstalledRecord;
use super::super::upgrade::installed_package;

impl PluginManager {
    /// 删掉一个 Bot：删它的容器，吊销它的模型网关凭据和 Matrix 设备；`keep_data` 为假时停用账号（不可
    /// 恢复）、删掉它的数据目录。它的收存密钥（`collect` 记成 `名字@Bot` 的）一并清掉。别的 Bot 的容器不动。
    pub async fn remove_bot(
        &self,
        plugin: &PluginId,
        bot: &str,
        keep_data: bool,
    ) -> Result<BotReport, InstallError> {
        self.remove_bot_checked(plugin, bot, keep_data, None).await
    }

    pub(in crate::plugin) async fn remove_bot_checked(
        &self,
        plugin: &PluginId,
        bot: &str,
        keep_data: bool,
        username: Option<&str>,
    ) -> Result<BotReport, InstallError> {
        let _changing = self.dependencies.changing.lock().await;
        let allocating = self.bot_allocation.lock().await;
        let (report, recovery) = self
            .remove_bot_locked(plugin, bot, keep_data, username)
            .await?;
        // 消费者的核对会重新获取分配锁。
        drop(allocating);
        let langs = self.owner_languages();
        let recovered = self
            .recover_capability_bot_consumers(recovery, &langs)
            .await;
        match (report, recovered) {
            (Err(error), Err(recovery)) => Err(error.with_note(&langs, &recovery.to_string())),
            (Err(error), _) | (_, Err(error)) => Err(error),
            (Ok(report), Ok(())) => Ok(report),
        }
    }

    /// 调用方按顺序持有 dependencies.changing、bot_allocation。
    async fn remove_bot_locked(
        &self,
        plugin: &PluginId,
        bot: &str,
        keep_data: bool,
        username: Option<&str>,
    ) -> Result<(Result<BotReport, InstallError>, BotRemovalRecovery), InstallError> {
        check_bot_name(bot).map_err(InstallError::Invalid)?;
        let record = self.store.load(plugin)?;
        if let Some(status) = self.status_of(plugin)
            && let Some(busy) = manager::busy(plugin, &status, &self.owner_languages())
        {
            return Err(busy);
        }
        let plugin_bots = self.store.bots().load(plugin)?;
        let entry = self.store.bots().removal_entry(plugin, bot)?;
        if let (Some(username), Some(entry)) = (username, &entry)
            && entry.keeper
                != (BotKeeper::User {
                    username: username.to_owned(),
                })
        {
            return Err(self.home_denied());
        }
        let replacements =
            self.check_capability_bot_removal(plugin, bot, &self.owner_languages())?;
        if let Some(entry) = &entry {
            self.store.bots().retire(plugin, bot, entry)?;
        }
        let (forgotten, recovery) = self
            .forget_capability_bot(plugin, bot, replacements, &self.owner_languages())
            .await?;
        let report = match forgotten {
            Ok(()) => {
                self.remove_bot_resources(plugin, bot, keep_data, record, plugin_bots, entry)
                    .await
            }
            Err(error) => Err(error),
        };
        Ok((report, recovery))
    }

    async fn remove_bot_resources(
        &self,
        plugin: &PluginId,
        bot: &str,
        keep_data: bool,
        record: Option<InstalledRecord>,
        mut plugin_bots: PluginBots,
        entry: Option<BotEntry>,
    ) -> Result<BotReport, InstallError> {
        // 先删容器，再吊销凭据和设备。
        for name in self.bot_containers(plugin, bot).await? {
            self.engine.remove_container(&name).await?;
        }
        self.delete_bot_web_clients(plugin, Some(bot)).await?;
        self.revoke_bot_credential(plugin, bot, &self.owner_languages())
            .await?;
        let mut report = BotReport {
            user_id: entry
                .as_ref()
                .map(|entry| entry.account.user_id.clone())
                .unwrap_or_default(),
            devices_removed: 0,
            deactivated: false,
        };
        if let Some(entry) = &entry {
            let matrix = self.matrix()?;
            let user = &entry.account.user_id;
            let devices = matrix.devices(user).await?;
            for device in &devices {
                matrix.delete_device(user, device).await?;
            }
            report.devices_removed = devices.len();
        }
        if let Some(record) = &record {
            let manifest = installed_package(record, &self.owner_languages())?.manifest;
            self.drop_bot_secrets(plugin, &manifest, bot)?;
        }
        self.release_bot_web(plugin, Some(bot))?;
        if let Some(record) = &record {
            let manifest = installed_package(record, &self.owner_languages())?.manifest;
            self.refresh_bot_core_aliases(&manifest).await?;
        }
        if !keep_data {
            self.remove_bot_volumes(plugin, bot).await?;
            let dir = self.cfg.apps_dir.join(plugin.slug()).join("bots").join(bot);
            match fs::remove_dir_all(&dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(InstallError::Storage(format!(
                        "删除 {} 失败：{e}",
                        dir.display()
                    )));
                }
            }
        }
        if !keep_data && let Some(entry) = &entry {
            self.matrix()?.deactivate(&entry.account.user_id).await?;
            report.deactivated = true;
        }
        plugin_bots.bots.remove(bot);
        self.store.bots().save(plugin, &plugin_bots)?;
        self.store.bots().forget_pending(plugin, bot)?;
        if !keep_data {
            self.store.bots().forget_retired(plugin, bot)?;
        }
        self.tool_policy().forget_bot(plugin.as_str(), bot);
        self.changed();
        tracing::info!(plugin = %plugin, bot, "Bot removed");
        Ok(report)
    }

    /// 删掉这个 Bot 收存的密钥（`collect.service` 是 Bot 服务时记成 `名字@Bot` 的那些）。
    fn drop_bot_secrets(
        &self,
        plugin: &PluginId,
        manifest: &Manifest,
        bot: &str,
    ) -> Result<(), InstallError> {
        let bot_services: std::collections::BTreeSet<&str> = manifest
            .bots
            .iter()
            .flat_map(|b| &b.services)
            .map(String::as_str)
            .collect();
        let mut secrets = self.store.secrets().load(plugin)?.unwrap_or_default();
        let mut changed = false;
        for (name, spec) in &manifest.secrets {
            let SecretSpec::Collect(spec) = spec else {
                continue;
            };
            if bot_services.contains(spec.service.as_str())
                && secrets.remove(collect_key(name, bot).as_str()).is_some()
            {
                changed = true;
            }
        }
        if changed {
            self.store.secrets().save(plugin, &secrets)?;
        }
        Ok(())
    }
}
