//! 核心的一键升级（ADR-0025）。
//!
//! 核心的管理接口 [`CORE_UPGRADE_PATH`] 收发这里的类型，客户端核心再加上断开期间的判断，做成
//! [`CoreUpgradeViewModel`] 交给壳。
//!
//! 核心可能比 App 新：核心多给的字段被忽略；枚举遇到不认识的取值时落到 `Other`，不让整份状态解析失败。

mod check;
mod compat;
mod errors;
mod paths;
mod requests;
mod run;
mod status;
#[cfg(test)]
mod tests;
mod version;
mod view;

pub use check::{CoreUpgradeCheck, CoreUpgradeOffer, CoreUpgradeProgress};
pub use compat::{
    CoreUpgradeBreakingPlugin, CoreUpgradeBreakingReason, CoreUpgradeCompat,
    CoreUpgradeCompatCategory, CoreUpgradeCompatDetail,
};
pub use errors::{CoreUpgradeFailure, CoreUpgradeProblem};
pub use paths::{CORE_UPGRADE_CHECK_PATH, CORE_UPGRADE_PATH};
pub use requests::{CoreUpgradeCheckRequest, CoreUpgradeRequest};
pub use run::{CoreUpgradePhase, CoreUpgradeRun, CoreUpgradeRunState};
pub use status::CoreUpgradeStatus;
pub use version::{CoreUpgradeTarget, CoreVersion};
pub use view::{CoreUpgradeStage, CoreUpgradeViewModel};
