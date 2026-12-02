use serde::{Deserialize, Serialize};

use super::catalog::ModelChoice;

/// `PUT` [`agent_model_current_path`](super::paths::agent_model_current_path) 的请求体。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectModel {
    pub provider: String,
    pub model: String,
    /// 看过插件的贵模型提示、点了确认。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirmed: bool,
}

/// `select` 的结果：要确认时 `confirm` 是插件给的一句说明，这次没保存。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelSelection {
    #[serde(default)]
    pub current: Option<ModelChoice>,
    #[serde(default)]
    pub confirm: Option<String>,
}
