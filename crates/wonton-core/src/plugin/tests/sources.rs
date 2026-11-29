//! 四种来源走同一条路（ADR-0031）：上传的包按暂存的来源安装，来源写在确认页上，主人可以主动换版本。
//!
//! 用例按被测行为分在 `sources/` 子模块，夹具都在 [`common`]。

use super::{langs, message};

#[path = "sources/added.rs"]
mod added;
#[path = "sources/common.rs"]
mod common;
pub(crate) use common::*;
#[path = "sources/inputs.rs"]
mod inputs;
#[path = "sources/switch.rs"]
mod switch;
#[path = "sources/upload.rs"]
mod upload;
