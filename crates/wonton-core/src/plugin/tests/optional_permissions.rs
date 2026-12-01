//! 可选权限、默认关（ADR-0057）：清单可以声明可选项，关着装、开着才兑现字段，主人能随时关掉，Bot 打开必发卡片。
//!
//! 用例按被测行为分在 `optional_permissions/` 子模块，夹具都在 [`common`]。

use super::langs;

mod common;
mod install;
mod manifest;
mod old_app;
mod switch;
mod upgrade;
mod views;
