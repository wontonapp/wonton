use serde::{Deserialize, Serialize};

use crate::SecretString;

/// `PUT` [`agent_model_provider_path`](super::paths::agent_model_provider_path) 的请求体。`key` 不回显、不进日志。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveModelKey {
    pub key: SecretString,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

/// `save_key` 的结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct KeyCheck {
    pub check: KeyCheckResult,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum KeyCheckResult {
    /// 服务商认了这把 key，已保存。
    Accepted,
    /// 服务商拒了，没保存。
    Rejected,
    /// 这家没法提前验证，照存了；能不能用要测试。
    Unverified,
    #[serde(other)]
    Other,
}
