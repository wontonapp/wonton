use serde::{Deserialize, Serialize};

/// `test` 的结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelTest {
    pub result: ModelTestResult,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub latency_ms: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum ModelTestResult {
    /// 真有回复。
    Ok,
    /// 服务商不认凭据（key 失效、登录过期）。
    Rejected,
    /// 连不上服务商。
    Unreachable,
    /// 服务商出错（额度用完、模型不存在等）。
    Upstream,
    /// 还没选模型。
    NoModel,
    #[serde(other)]
    Other,
}
