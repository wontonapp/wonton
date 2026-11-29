use serde::{Deserialize, Serialize};

/// Bot 此刻在做什么，也是状态头像的状态（[`StateAvatars::states`](crate::StateAvatars) 的键）。客户端核心合成（规则见 ADR-0044），
/// 壳按它选状态头像。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum BotActivity {
    Idle,
    /// 有模型请求在途。
    Thinking,
    /// 有工具调用在进行，或在聊天里“正在输入”。
    Working,
    /// 在等主人回答确认卡片。
    Waiting,
    /// 插件启动失败、健康检查不过，或这一轮运行异常结束。
    Error,
    /// 插件没在运行：在安装、升级、启动，或者被停了。
    Offline,
}

impl BotActivity {
    /// 按 ADR-0126 状态表的顺序。
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::Thinking,
        Self::Working,
        Self::Waiting,
        Self::Error,
        Self::Offline,
    ];

    /// 在 [`StateAvatars::states`](crate::StateAvatars::states) 里的键。
    pub fn key(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Error => "error",
            Self::Offline => "offline",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.key() == key)
    }
}

/// [`BOT_ACTIVITY_PATH`](crate::BOT_ACTIVITY_PATH) 的响应：核心看得到的事实，合成状态在客户端核心。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BotActivityReport {
    /// 任何一个 Bot 的事实变了就加一；下次请求带上它。核心重启后从头算，客户端见到变小了就当成新的。
    pub rev: u64,
    pub bots: Vec<BotActivityFacts>,
}

/// 一个 Bot 此刻的事实；不包含按请求者计算的网页访问权限。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BotActivityFacts {
    pub plugin_id: String,
    /// 核心记录的 Bot 名；缺少时表示未提供，不从 Matrix 用户名反推，也不补成默认 Bot。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
    /// Bot 的 Matrix 用户 ID。
    pub user_id: String,
    /// 请求者能不能和它聊天；不能或不确定时，下面的活动和 `running` 已按请求者抹平（都为假/零）。
    #[serde(default)]
    pub chat: crate::BotChatAvailability,
    /// 插件在运行，健康检查过了；不能聊时也按假给。
    pub running: bool,
    /// 经核心的模型网关入口、还没结束的请求数（流式的到最后一块为止）。
    pub model_requests: u32,
    /// 经 MCP 总线、还没返回的工具调用数，不含在等主人确认的。
    pub tool_calls: u32,
    /// 这个 Bot 发起、在等主人回答的确认卡片数（MCP 工具和 ACP 的权限请求）。
    pub waiting: u32,
    /// 核心改过这个 Bot 的资料就加一，客户端见到变了就重新取资料。
    pub profile_rev: u64,
}
