use serde::{Deserialize, Serialize};

/// 核心返回的错误类别（`error.kind`）。连不上家里由客户端核心自己判断，不在这里。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum AgentModelsFailure {
    /// 没有 `model_settings` 权限，或这个 Bot 不归他管。
    Forbidden,
    /// 没装这个插件，或插件里没有这个 Bot。
    NotInstalled,
    /// 容器没在跑，或命令退出 [`EXIT_NOT_READY`](super::limits::EXIT_NOT_READY)。
    NotReady,
    /// 插件没声明 `agent.models`。
    Unsupported,
    /// 插件不认识这个服务商或登录会话。
    NotFound,
    /// 输入不合法，`field` 说哪一项。
    InvalidInput,
    /// 命令失败、超时或输出不合格。
    Upstream,
    #[serde(other)]
    Other,
}
