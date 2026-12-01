//! 连接失败的可读说明与原始诊断分开；不从底层错误字符串猜类别或超时。
//!
//! 各职责分在同名子模块。

mod message;
mod pairing;
mod redact;

pub(super) use message::{diagnostic, seconds, summary};
pub(super) use pairing::{pairing, pairing_message, pairing_reason_key};
pub(super) use redact::{redact, redact_relays};

#[cfg(test)]
#[path = "failure_tests.rs"]
mod failure_tests;
