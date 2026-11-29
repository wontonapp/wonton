use serde::{Deserialize, Serialize};

use super::name::BotNameProblem;

/// 改资料失败。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BotProfileProblem {
    pub reason: BotProfileFailure,
    /// 诊断信息（英文），放进默认收起的“详情”。
    pub detail: String,
}

/// 改资料失败的类别，壳按它写文字。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BotProfileFailure {
    /// 连不上家里的服务器。
    TransportUnavailable,
    /// 插件没装、没有 Bot，或 Matrix 还没登录好。
    NotReady,
    /// 名字不行。
    InvalidName { problem: BotNameProblem },
    /// 文件不行。
    MediaRejected { problem: AvatarMediaProblem },
    /// 家里的服务器或 Matrix 出错。
    Upstream,
    /// 只有主人的接口，家人的设备改不了（ADR-0045）。
    PermissionRequired,
    #[serde(other)]
    Other,
}

/// 头像文件不行的原因（核心的 `media_rejected` 错误也带它）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum AvatarMediaProblem {
    /// 不是支持的格式，或者文件头和内容对不上。
    Format,
    /// 超过 [`MAX_AVATAR_BYTES`](crate::MAX_AVATAR_BYTES)。
    TooLarge,
    /// 边长超过 [`MAX_AVATAR_EDGE`](crate::MAX_AVATAR_EDGE)。
    TooBig,
    NotSquare,
    /// 超过 [`MAX_AVATAR_DURATION_MS`](crate::MAX_AVATAR_DURATION_MS)。
    TooLong,
    /// 读不出宽高或时长。
    Unreadable,
    #[serde(other)]
    Other,
}
