//! 升级器的行为测试：给定主机的情况，断言结果、状态文件和对主机的副作用。
//!
//! 用例按被测行为分在 `updater_tests/` 子模块，夹具都在 [`common`]。

mod cancel;
mod common;
mod completing;
mod components;
mod disk;
mod failures;
mod migration;
mod resume;
mod rollback;
mod window;
