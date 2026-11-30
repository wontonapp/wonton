//! `wonton-core plugin check` 和 `pack`：插件作者发布前看到的检查结果，开发时上传的插件包。
//!
//! 用例按被测行为分在 `check/` 子模块，夹具都在 [`common`]。

use super::{langs, message};

mod common;
mod element_call;
mod images;
mod manifest;
mod official;
mod package;
mod tabs;
mod trust;
mod webui;
