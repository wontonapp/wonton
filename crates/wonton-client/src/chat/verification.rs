//! 一次 SAS 自我验证的操作与快照；SDK 完成后还要等私钥和备份确实可用。
//!
//! 入口在 [`api`]，流程在 [`flow::run`] 的任务里推进；快照和失败文案进聊天视图（[`snapshot`]）。

mod api;
mod commands;
mod flow;
mod incoming;
mod keys;
mod session;
mod snapshot;
mod state;
mod watch;

pub(super) use self::keys::keys_ready;
pub(super) use self::session::{active, attempt_id, current_link};
pub(super) use self::snapshot::failed_attempt;
pub(super) use self::state::{Command, Control};
