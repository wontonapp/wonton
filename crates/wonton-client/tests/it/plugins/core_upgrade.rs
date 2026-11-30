//! 核心的一键升级在 App 里怎么显示（ADR-0025 的“App 显示”）。
//! 阶段等待使用快照订阅；watch 会合并中间值，限时阶段的等待者要先于触发它的请求挂起，并一直 poll 到交出阶段：
//! 快照里有值不代表等待者下一次 poll 就绪。

use std::sync::Arc;

use axum::http::Method;
use wonton_client::{
    Action, CoreUpgradeBreakingPlugin, CoreUpgradeBreakingReason, CoreUpgradeCheck,
    CoreUpgradeCompat, CoreUpgradeCompatCategory, CoreUpgradeFailure, CoreUpgradePhase,
    CoreUpgradeRunState, CoreUpgradeStage, CoreUpgradeStatus, HomeStatus, SettingsEntry,
};

use super::rig::{Rig, WAIT, core_error};

mod common;
use common::*;

#[path = "core_upgrade/compat.rs"]
mod compat;
#[path = "core_upgrade/connection.rs"]
mod connection;
#[path = "core_upgrade/reopen.rs"]
mod reopen;
#[path = "core_upgrade/report.rs"]
mod report;
#[path = "core_upgrade/skip.rs"]
mod skip;
#[path = "core_upgrade/start.rs"]
mod start;
