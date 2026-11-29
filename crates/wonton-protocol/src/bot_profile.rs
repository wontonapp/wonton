//! Bot 的名字、头像和状态头像（ADR-0044）。
//!
//! - 名字和静态头像是 Bot 账号的 Matrix 资料 `displayname`、`avatar_url`；状态头像是资料里的自定义字段
//!   [`AVATARS_FIELD`]（MSC4133），格式是 [`StateAvatars`]。会说 Matrix 的 Agent 也能自己写它。
//! - 核心的管理接口：[`BOT_ACTIVITY_PATH`] 长轮询各 Bot 的事实（[`BotActivityReport`]），
//!   [`bot_profile_path`] 由主人改资料（[`BotProfileUpdate`]）。
//! - 客户端核心把事实和 Matrix 的 typing 合成 [`BotActivity`]，连同资料放进 [`BotView`]。
//!
//! 核心可能比 App 新：核心多给的字段被忽略；枚举遇到不认识的取值时落到 `Other`。

mod access;
mod activity;
mod avatar;
mod errors;
mod limits;
mod name;
mod paths;
mod profile;
#[cfg(test)]
mod tests;

pub use access::{
    AccessSource, BotChatAvailability, BotChatUnavailable, BotPluginAccess, BotPluginAccessUpdate,
    DefaultBotVisibility,
};
pub use activity::{BotActivity, BotActivityFacts, BotActivityReport};
pub use avatar::{AvatarImage, AvatarKind, AvatarMedia, AvatarUpload, StateAvatar, StateAvatars};
pub use errors::{AvatarMediaProblem, BotProfileFailure, BotProfileProblem};
pub use limits::{MAX_AVATAR_BYTES, MAX_AVATAR_DURATION_MS, MAX_AVATAR_EDGE, MAX_BOT_NAME_CHARS};
pub use name::{BotNameProblem, check_bot_name};
pub use paths::{
    AVATARS_FIELD, BOT_ACTIVITY_PATH, BOT_ACTIVITY_WAIT_SECS, bot_plugin_access_path,
    bot_profile_path,
};
pub use profile::{AvatarChange, BotProfileUpdate, BotProfileUpdated, BotView, DangerModeView};
