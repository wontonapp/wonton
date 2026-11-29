/// Bot 资料里状态头像那个字段的名字。
pub const AVATARS_FIELD: &str = "app.wonton.avatars";

/// `GET <base>/_wonton/api/bots/activity?after=<rev>`：比 `after` 新的 [`BotActivityReport`](crate::BotActivityReport)；没有更新的就挂住，
/// 最多 [`BOT_ACTIVITY_WAIT_SECS`] 秒后返回当前的。不带 `after` 时立即返回。
pub const BOT_ACTIVITY_PATH: &str = "/_wonton/api/bots/activity";

/// 长轮询最多挂住多久。客户端的超时要比它长。
pub const BOT_ACTIVITY_WAIT_SECS: u64 = 25;

/// `PUT <base>/_wonton/api/bots/<插件 ID>/profile`：主人改这个插件的 Bot 的资料。
pub fn bot_profile_path(plugin_id: &str) -> String {
    format!("/_wonton/api/bots/{plugin_id}/profile")
}

/// `GET` 取、`PUT` 改（请求体 [`BotPluginAccessUpdate`](crate::BotPluginAccessUpdate)），都返回 [`BotPluginAccess`](crate::BotPluginAccess)。只有主人能用。
pub fn bot_plugin_access_path(plugin_id: &str, bot: &str, target_plugin_id: &str) -> String {
    format!("/_wonton/api/bots/{plugin_id}/{bot}/plugin-access/{target_plugin_id}")
}
