//! 商店（插件规范的“官方索引”“社区插件”）：本地的索引目录、按索引核对的官方插件、GitHub 上的社区插件。
//!
//! 用例按被测行为分在 `store/` 子模块，夹具都在 [`common`]。

use super::langs;

pub(crate) use crate::plugin::store::Store;

#[path = "store/common.rs"]
mod common;

#[path = "store/community.rs"]
mod community;
#[path = "store/details.rs"]
mod details;
#[path = "store/install.rs"]
mod install;
#[path = "store/official.rs"]
mod official;
#[path = "store/remote_index.rs"]
mod remote_index;
