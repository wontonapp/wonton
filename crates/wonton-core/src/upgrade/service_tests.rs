//! 核心这边的行为测试：查新版本、发起、取消、看住升级器、冻结插件。
//!
//! 用例按被测行为分在 `service_tests/` 子模块，夹具都在 [`common`]。

mod cancel;
mod check;
mod common;
mod download;
mod install;
mod start;
mod supervise;
mod watchdog;
