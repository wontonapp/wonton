use serde::{Deserialize, Serialize};

/// 这台主机满不满足一项要求。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum RequirementStatus {
    Met,
    /// 不满足，装不了，`blocked` 写着原因。
    Unmet,
    /// 可选的要求不满足：照常装，少点能力（如没有显卡，退回 CPU）。
    Degraded,
    /// 查不出来，或者比这个 App 新的状态。
    #[serde(other)]
    Unknown,
}

/// 插件对宿主的一项要求。文字由核心写好，壳照着显示。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RequirementLine {
    /// 如“需要 2G 内存”。
    pub text: String,
    pub status: RequirementStatus,
    /// 不满足或查不出来时缺什么，如“这台主机只有 1.5 GB 内存”。
    pub problem: Option<String>,
}
