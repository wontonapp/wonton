//! 扫码加入的请求和结果。

use serde::{Deserialize, Serialize};

/// 一条扫码加入的请求。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct JoinRequest {
    /// 核心分配的请求 ID；同意、拒绝按它认。
    pub id: String,
    /// 邀请时定的用户名。
    pub username: String,
    /// 邀请时填的显示名。
    pub display_name: String,
    /// 邀请时定的角色（[`super::RoleDef::id`]）。
    pub role_id: String,
    /// 扫码的设备自报的名字。
    pub device_name: String,
    /// Unix 毫秒。
    pub requested_at_ms: u64,
}

/// [`super::JOIN_REQUESTS_PATH`] 的 `GET`：还没处理的请求。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct JoinRequestList {
    pub requests: Vec<JoinRequest>,
}

/// 被邀请的人那一边，交上邀请码以后的结果。经配对协议（`wonton-tunnel` 的 `PairResponse::Joining`）送到被邀请的
/// 设备；管理员同意时不发它，服务端直接回 `Paired`，所以 `Approved` 只是类型里留着的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum JoinOutcome {
    /// 等管理员同意。同一个码再交上来一直是这个结果，直到同意或拒绝。
    Pending,
    /// 管理员同意了。
    Approved,
    /// 管理员拒绝了，这张码也作废了。
    Rejected,
    /// 这张码已经被别的设备用过。
    CodeUsed,
    /// 比这个 App 新的服务端给的结果，按 [`Self::Pending`] 处理。
    #[serde(other)]
    Other,
}
