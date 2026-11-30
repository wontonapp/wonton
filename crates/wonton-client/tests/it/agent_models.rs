//! 一个 Bot 的模型页（ADR-0129）的行为测试：动作各打各的接口，登录自己轮询到有结果，失败按类别落进 ViewModel。
//! 对面是本机假扮的核心。
//!
//! 用例按被测行为分在 `agent_models/` 子模块，夹具都在 [`common`]。

mod common;
mod key;
mod listing;
mod login;
mod model;
