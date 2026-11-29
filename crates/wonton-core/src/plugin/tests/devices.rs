//! 按类交给插件设备（ADR-0036）：契约（清单写法）和行为（选中的盘只读、没选不挂、升级保留、卸载释放、拔插恢复）。
//!
//! 用例按被测行为分在 `devices/` 子模块，夹具都在 [`common`]。

use super::{langs, message, package};

#[path = "devices/common.rs"]
mod common;
pub(crate) use common::*;

#[path = "devices/disks.rs"]
mod disks;
#[path = "devices/handover.rs"]
mod handover;
#[path = "devices/hotplug.rs"]
mod hotplug;
#[path = "devices/manifest.rs"]
mod manifest;
#[path = "devices/preview.rs"]
mod preview;
#[path = "devices/upgrade.rs"]
mod upgrade;
