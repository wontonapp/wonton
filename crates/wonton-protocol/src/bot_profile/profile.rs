use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::access::BotChatAvailability;
use super::activity::BotActivity;
use super::avatar::{AvatarImage, StateAvatar};
use super::errors::BotProfileProblem;
use crate::{BotChatSettings, BotRef, BotWebPage, BotWebView};

/// 危险模式的状态：只有主人能给自己的私人 Bot 开（ADR-0091）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DangerModeView {
    pub enabled: bool,
    /// 主人现在能不能改这个开关；不能时 `reason` 说为什么。
    pub can_toggle: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

/// [`bot_profile_path`](crate::bot_profile_path) 的请求体。没写的项不改。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotProfileUpdate {
    /// 新名字，过 [`check_bot_name`](crate::check_bot_name)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 静态头像。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<AvatarChange>,
    /// 改哪几个状态头像。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub states: BTreeMap<BotActivity, AvatarChange>,
    /// 换成云朵：核心合成静态头像和状态头像写进资料，清掉主人传的那组。和 `avatar`、`states` 不同时给。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<crate::BotCloud>,
}

/// 换成一个已经传到媒体库的文件，或者清掉。核心按文件头检查它（[`MAX_AVATAR_EDGE`](crate::MAX_AVATAR_EDGE) 等）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AvatarChange {
    Set {
        /// `mxc://` 地址。
        url: String,
        /// 视频的首帧（`mxc://`）。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        poster: Option<String>,
    },
    Clear,
}

/// [`bot_profile_path`](crate::bot_profile_path) 的响应。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotProfileUpdated {
    pub profile_rev: u64,
}

/// App 里显示的一个 Bot：已装插件的 Bot，资料来自 Matrix，状态来自核心和 typing。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BotView {
    pub user_id: String,
    pub bot: BotRef,
    /// 当前人能不能和它聊天；不能时 `activity` 为空，壳显示原因并禁用输入；未知时壳照常能发。
    #[serde(default)]
    pub availability: BotChatAvailability,
    /// 这是全家共用的共享 Bot（不是某一个人的私人 Bot）。
    #[serde(default)]
    pub shared: bool,
    /// 危险模式：开着时在 Bot 资料页和聊天页标题处标出来（ADR-0091）。核心还不知道时为空。
    #[serde(default)]
    pub danger: Option<DangerModeView>,
    /// 由当前请求者的身份决定；未核实、断线或切换账号时为空，不能借用插件的默认网页地址。
    #[serde(default)]
    pub web: Option<BotWebView>,
    /// 和 [`Self::web`] 同时写：网页属于这个 Bot 时是它的地址，能打开的入口和地址都看这个字段；
    /// 权限由核心的网关判断（家人要主人开放），壳不自己判断。
    #[serde(default)]
    pub web_page: Option<BotWebPage>,
    /// Matrix 显示名；还没取到资料时是插件名。
    pub name: String,
    /// 静态头像；没设时为空，壳用插件图标。
    pub avatar: Option<AvatarImage>,
    /// 设了头像的状态，按 [`BotActivity::ALL`](crate::BotActivity::ALL) 的顺序。
    pub state_avatars: Vec<StateAvatar>,
    /// 为空表示不确定：App 没连上家里的服务器，或最近没取到状态。这时只显示静态头像。
    pub activity: Option<BotActivity>,
    /// 主人在 App 里改的资料还在提交。
    pub saving: bool,
    /// 最近一次改资料失败；壳显示后用 [`BotAction::DismissBotProfileProblem`](crate::BotAction::DismissBotProfileProblem) 清掉。
    pub problem: Option<BotProfileProblem>,
    /// Bot 资料页“显示”一节（ADR-0060）。
    pub chat: BotChatSettings,
    /// 资料里的云朵（[`crate::CLOUD_FIELD`]）；为空时头像来源是主人自己的图，或者还没设头像。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub cloud: Option<crate::BotCloud>,
    /// 头像来源是主人自己的图（不是插件清单的默认图，也不是云朵）。资料页据此标二选一的“自己的图”；
    /// 和 `cloud` 不会同时为真。插件默认图也写在 `avatar` 上，所以单看 `avatar` 分不出来。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = false))]
    pub custom_media: bool,
    /// 现在的状态该用的表情素材 ID（ADR-0126 的“状态头像”）；没有云朵或状态不确定时为空。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub face: Option<String>,
}

impl BotView {
    /// 现在该播的状态头像：这个状态的，没有时用待机的；为空时显示静态头像。
    pub fn current_state_avatar(&self) -> Option<&AvatarImage> {
        let find = |state: BotActivity| {
            self.state_avatars
                .iter()
                .find(|a| a.state == state)
                .map(|a| &a.image)
        };
        let state = self.activity?;
        find(state).or_else(|| find(BotActivity::Idle))
    }
}
