use serde::{Deserialize, Serialize};

/// Bot 资料页里的一项工具插件或技能。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BotPluginAccess {
    pub plugin_id: String,
    pub source: AccessSource,
    pub enabled: bool,
}

/// 插件因全局范围还是指定范围对这个 Bot 生效。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum AccessSource {
    Global,
    Specified,
    #[serde(other)]
    Other,
}

/// [`bot_plugin_access_path`](crate::bot_plugin_access_path) 的请求体，单独关掉会覆盖插件范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BotPluginAccessUpdate {
    pub enabled: bool,
}

/// 默认 Bot 身份对当前请求者的投影；不代表某个房间的发送资格或运行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum DefaultBotVisibility {
    /// 已核实当前人能看到此默认 Bot 的身份。
    Visible,
    /// 已核实当前人没有可披露的这个默认 Bot，不代表其他 Bot 不存在。
    Absent,
    /// 无法核实可见性；不能解释为没有 Bot 或确定被拒绝。
    Unknown,
    #[serde(other)]
    Other,
}

/// 当前请求者能不能和这个 Bot 聊天（ADR-0045、ADR-0088）。身份可见不等于能聊：共享 Bot、别人的私人 Bot
/// 都按归属、成立的联系人和角色算。`Unknown` 既不是能用也不是确定不能用，壳照常放行发送（进离线队列），
/// 只多写一句还没核实。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum BotChatAvailability {
    Available,
    Unavailable {
        reason: BotChatUnavailable,
    },
    /// 还核实不了（身份、记录、联系人或角色读不到，或者核心不可达、核心还是旧版）：壳照实说不知道，不拦发送。
    #[default]
    #[serde(other)]
    Unknown,
}

/// 当前请求者不能和这个 Bot 聊天的原因，壳按它写文字。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum BotChatUnavailable {
    /// 别人的私人 Bot，没给这个人授权。旧核心还发 `other_private_bot`，反序列化接受。
    #[serde(alias = "other_private_bot")]
    OwnerPrivate,
    /// 邀请过，还没成立：等主人同意或等对方接受。
    ContactPending,
    /// 授权过，现在没有成立的联系人记录。旧核心还会发；新核心的拒绝/查无此人发 [`Self::ContactDeclined`]，这个值留给旧端。
    GrantNotActive,
    /// 对方拒绝过，或对方服务器上没这个人。
    ContactDeclined,
    /// 家庭共享 Bot，但这个人的角色听不了共享 Bot。
    RoleLacksSharedBots,
    /// 插件没开给这个人，插件页和联系人列表都拿不到它。
    AppNotShared,
    /// 插件装过、Bot 记录没建出来。
    BotMissing,
    #[serde(other)]
    Other,
}

impl From<BotChatAvailability> for crate::BotAccess {
    /// 只有“能不能聊”时补不出凭什么，能聊按联系人算；需要自己的、共享的区分时用 [`crate::SharedBot::access`]。
    fn from(availability: BotChatAvailability) -> Self {
        match availability {
            BotChatAvailability::Available => Self::Contact,
            BotChatAvailability::Unavailable { reason } => Self::Unusable { reason },
            BotChatAvailability::Unknown => Self::Unknown,
        }
    }
}
