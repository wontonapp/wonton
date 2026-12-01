//! 建 Bot：插件加一个私人 Bot、主人建共享 Bot、安装时代默认 Bot 登录。

use wonton_protocol::{BotKeeper, BotRef, NewSharedBot};

use super::super::bot_services::DEFAULT_BOT;
use super::super::bots::is_bot;
use super::super::lifecycle::Undo;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Permission, PluginId, PluginKind};
use super::super::package::PluginPackage;
use super::super::upgrade::installed_package;
use super::BotCreated;
use crate::matrix::ProvisionedBot;

impl PluginManager {
    /// 给插件加一个 Bot。私人 Bot 的归属人在 `keeper` 里；共享 Bot 是 [`BotKeeper::Household`]。
    /// 插件没有声明 `bots` 时回明确的错误，不退回成单 Bot。
    pub async fn add_bot(
        &self,
        plugin: &PluginId,
        bot: &str,
        keeper: BotKeeper,
    ) -> Result<BotCreated, InstallError> {
        self.ensure_bot(plugin, bot, keeper, false).await
    }
    /// 主人建一个共享 Bot：归全家，由主人管。主房间先交给主人，拉进家庭群是后续任务。
    pub async fn create_shared_bot(&self, req: &NewSharedBot) -> Result<BotRef, InstallError> {
        let plugin =
            PluginId::parse(&req.plugin_id).map_err(|e| InstallError::Invalid(e.to_string()))?;
        let record = self
            .store
            .load(&plugin)?
            .ok_or_else(|| InstallError::NotInstalled(plugin.to_string()))?;
        let package = installed_package(&record, &self.owner_languages())?;
        let manifest = &package.manifest;
        if manifest.bots.is_none() || manifest.kind != PluginKind::Agent {
            return Err(InstallError::Invalid(format!(
                "插件 {plugin} 没有声明 bots，不支持多个 Bot"
            )));
        }
        // storage.home 挂的是归属人的私人空间；共享 Bot 归全家，没有私人空间。
        if manifest
            .permissions
            .iter()
            .any(|p| matches!(p, Permission::StorageHome { .. }))
        {
            return Err(InstallError::Invalid(
                "这个插件申请了 storage.home（挂私人空间），不能建成共享 Bot：私人 Bot 是归属人的，\
                 共享 Bot 归全家、没有私人空间"
                    .to_owned(),
            ));
        }
        self.add_bot(&plugin, &req.bot, BotKeeper::Household)
            .await?;
        Ok(BotRef {
            plugin_id: plugin.to_string(),
            bot: req.bot.clone(),
        })
    }
    /// 安装时代默认 Bot 登录（归属人是主人），失败时回滚吊销设备。没有 Bot 的插件返回 `None`。
    pub(in crate::plugin) async fn provision_default_bot(
        &self,
        package: &PluginPackage,
        undo: &mut Undo,
    ) -> Result<Option<ProvisionedBot>, InstallError> {
        let manifest = &package.manifest;
        if !is_bot(manifest) {
            return Ok(None);
        }
        let keeper = BotKeeper::User {
            username: self.cfg.owner.clone(),
        };
        let bot = self
            .provision_bot_locked(&manifest.id, manifest, DEFAULT_BOT, keeper, package)
            .await?;
        undo.bot = Some((manifest.id.clone(), DEFAULT_BOT.to_owned(), bot.clone()));
        Ok(Some(bot))
    }
}
