//! 管理接口给 App 的视图：已安装列表、详情、安装预览和图标。
//! 用例按被测行为分在 `views/` 子模块，夹具都在 [`common`]。

mod browse;
mod common;
mod icons;
mod listing;
mod preview;
mod preview_host_network;
mod preview_privileges;
mod revision;
mod tabs;
mod urls;

pub(super) use super::super::host_relay;
pub(super) use super::langs;
pub(crate) use common::*;
