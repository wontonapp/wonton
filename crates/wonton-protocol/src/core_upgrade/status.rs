use serde::{Deserialize, Serialize};

use super::check::CoreUpgradeCheck;
use super::run::CoreUpgradeRun;
use super::version::CoreVersion;

/// 核心的管理接口返回的升级状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeStatus {
    /// 正在运行的版本。
    pub current: CoreVersion,
    /// 跟的渠道：`WONTON_CORE_SOURCE` 的 tag，如 `stable`。不跟渠道时为空。
    pub channel: Option<String>,
    pub check: CoreUpgradeCheck,
    /// 这次或上次升级；没有状态文件时为空。
    pub run: Option<CoreUpgradeRun>,
}
