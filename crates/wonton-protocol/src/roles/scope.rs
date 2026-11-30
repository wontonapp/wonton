//! 能打开的应用和在哪些应用里当管理员。

use serde::{Deserialize, Serialize};

/// 能打开哪些应用。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AppScope {
    /// 全部，包括以后装的。
    All,
    Selected {
        plugin_ids: Vec<String>,
    },
    /// 按“一个都没有”处理。
    #[serde(other)]
    Other,
}

impl AppScope {
    pub fn allows_plugin(&self, plugin_id: &str) -> bool {
        match self {
            Self::All => true,
            Self::Selected { plugin_ids } => plugin_ids.iter().any(|id| id == plugin_id),
            Self::Other => false,
        }
    }
}

/// 在哪些应用里当管理员。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AdminScope {
    /// 能打开的全部。
    AllOpenable,
    Selected {
        plugin_ids: Vec<String>,
    },
    /// 一个都没有。不叫 `None`：Swift 里和 `Optional.none` 撞。
    #[serde(rename = "none")]
    NoApps,
    /// 按 [`Self::NoApps`] 处理。
    #[serde(other)]
    Other,
}
impl AdminScope {
    /// 只有同时能打开这个应用的人才是这个应用的管理员。
    pub fn allows_plugin(&self, plugin_id: &str) -> bool {
        match self {
            Self::AllOpenable => true,
            Self::Selected { plugin_ids } => plugin_ids.iter().any(|id| id == plugin_id),
            Self::NoApps | Self::Other => false,
        }
    }
}
