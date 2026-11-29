//! 按用户、令牌、名字查 Bot，和记录在案的名单。

use wonton_protocol::BotKeeper;

use super::super::manager::PluginManager;
use super::super::manifest::PluginId;
use super::super::store::StoreError;
use super::store::{PluginBots, localpart};
use crate::matrix::BotAccount;

impl PluginBots {
    /// 这个 Bot 的 Matrix 用户 ID。
    pub fn user_id(&self, bot: &str) -> Option<&str> {
        self.bots.get(bot).map(|e| e.account.user_id.as_str())
    }

    /// 这个用户 ID 是不是记录在案的 Bot。
    pub fn has_user(&self, user_id: &str) -> bool {
        self.bots.values().any(|e| e.account.user_id == user_id)
    }
}

impl PluginManager {
    /// 这个房间里的 Bot 的名字（Matrix 用户名）。M1 的 Bot 只在自己的主房间里，核心不在别的房间里，也查不了成员。
    pub fn bots_in_room(&self, room: &str) -> Result<Vec<String>, StoreError> {
        self.store.bots().localparts_in_room(room)
    }

    /// Matrix 用户 ID 是哪个插件的哪个 Bot，卡片发给谁：私人 Bot 是归属人，共享 Bot 是主人。认不出时是 `None`。
    pub fn bot_by_user(&self, user_id: &str) -> Option<(PluginId, String, String)> {
        let all = self
            .store
            .bots()
            .all()
            .inspect_err(|error| tracing::warn!(error = %error, "读 Bot 记录失败"))
            .ok()?;
        all.into_iter().find_map(|(id, bots)| {
            bots.bots
                .into_iter()
                .find(|(_, entry)| entry.account.user_id == user_id)
                .map(|(bot, entry)| (id, bot, self.keeper_user(&entry.keeper)))
        })
    }

    /// 总线令牌认出的这个插件的 Bot：令牌对不上就是没有。
    pub fn bot_by_token(&self, id: &PluginId, token: &str) -> Option<(String, BotKeeper)> {
        let bots = self.store.bots().load(id).ok()?;
        bots.bots
            .into_iter()
            .find(|(_, entry)| crate::secret::constant_time_eq(&entry.bus_token, token))
            .map(|(bot, entry)| (bot, entry.keeper))
    }

    /// 一个 Bot 的 Matrix 账号和主房间；没有这个 Bot 的记录、或记录读不出来时为空。
    pub fn bot_account(&self, id: &PluginId, bot: &str) -> Option<BotAccount> {
        let bots = self
            .store
            .bots()
            .load(id)
            .inspect_err(|error| tracing::warn!(plugin = %id, %error, "读 Bot 记录失败"))
            .ok()?;
        bots.bots.get(bot).map(|entry| entry.account.clone())
    }

    /// 一个 Bot 的 Matrix 用户名（localpart）；没有这个 Bot 的记录时为空。
    pub fn bot_localpart(&self, id: &PluginId, bot: &str) -> Result<Option<String>, StoreError> {
        let bots = self.store.bots().load(id)?;
        Ok(bots
            .bots
            .get(bot)
            .and_then(|entry| localpart(&entry.account.user_id).map(str::to_owned)))
    }

    /// 记录在案的 Bot 名，按名字排序。记录读不出来时是空：调用方按“没有 Bot”处理。
    pub(crate) fn bot_names(&self, id: &PluginId) -> Vec<String> {
        self.store
            .bots()
            .load(id)
            .map(|bots| bots.bots.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// 同 [`Self::bot_names`]，但读不了 Bot 记录时报错：核对容器不能把读失败当成没有 Bot。
    pub(in crate::plugin) fn stored_bot_names(
        &self,
        id: &PluginId,
    ) -> Result<Vec<String>, StoreError> {
        Ok(self.store.bots().load(id)?.bots.into_keys().collect())
    }

    /// 这个插件有没有 Bot 记录：有的插件调用总线必须带令牌认 Bot。
    pub fn has_bots(&self, id: &PluginId) -> bool {
        self.store
            .bots()
            .load(id)
            .map(|bots| !bots.bots.is_empty())
            .unwrap_or(false)
    }

    /// 这个用户 ID 是不是这个插件自己的 Bot：Bot 的 Matrix 入口用它放行本插件的 Bot、拒绝别人的令牌。
    pub fn is_bot_user(&self, id: &PluginId, user_id: &str) -> bool {
        self.store
            .bots()
            .load(id)
            .map(|bots| bots.has_user(user_id))
            .unwrap_or(false)
    }
}
