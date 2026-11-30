//! 收件箱协议的契约测试：线上形状、未知值、旧数据缺字段、字段上限。
//!
//! 各契约分在同名子模块，共用的条目夹具在 `common`。

use serde_json::{Value, json};

use crate::inbox::*;
use crate::inbox_validate::*;

#[path = "inbox_tests/common.rs"]
mod common;
pub(super) use common::*;
#[path = "inbox_tests/answers.rs"]
mod answers;
#[path = "inbox_tests/compat.rs"]
mod compat;
#[path = "inbox_tests/confirms.rs"]
mod confirms;
#[path = "inbox_tests/limits.rs"]
mod limits;
#[path = "inbox_tests/notices.rs"]
mod notices;
#[path = "inbox_tests/pages.rs"]
mod pages;
#[path = "inbox_tests/recaps.rs"]
mod recaps;
#[path = "inbox_tests/wire.rs"]
mod wire;
