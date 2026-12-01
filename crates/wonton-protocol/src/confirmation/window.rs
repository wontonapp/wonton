//! 放行时段（ADR-0024）：这个 Bot 调这个插件，到期前不再发卡片。

use serde::{Deserialize, Serialize};

/// 放行时段：这个 Bot 调这个插件，到期前不再发卡片。卡片只在时段开始和结束时更新。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmationWindow {
    /// 到期时间，Unix 毫秒。
    pub expires_at_ms: u64,
    /// 放行了多少次，不算打开时段的这次。核心重启后说不清，是 `None`。
    pub allowed: Option<u32>,
    /// 结束的原因。还没结束时是 `None`，这时显示“停止”按钮。
    pub ended: Option<WindowEnd>,
}

/// 放行时段为什么结束。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum WindowEnd {
    Expired,
    Stopped,
    CoreRestarted,
    /// 不认识的原因：核心比 App 新。
    #[serde(other)]
    Unknown,
}
