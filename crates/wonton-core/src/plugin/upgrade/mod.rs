//! 升级已装的插件（ADR-0017 的“升级”、插件规范的“升级”）：检查新版本（[`offers`]），预览，主人确认后换容器（[`run`]）。
//! 按预览给的摘要升级：主人确认的就是装上的，来源在这之间变了就要重新预览、重新确认。

mod adopt;
mod check;
mod dependencies;
mod errors;
mod offers;
mod prepare;
mod record;
mod run;
mod run_rollback;
mod run_swap;
mod start;
mod versions;

pub(in crate::plugin) use check::installed_package;
pub use offers::Upgrades;
pub(super) use prepare::switched_on;
pub use prepare::{UpgradeSwitches, UpgradeTo};
pub(super) use versions::{newer, pinned};
