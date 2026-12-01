//! 完成标准的逐条验证（任务卡第 2 块）：给定操作序列，断言 [`AgentChainsViewModel`]
//! 或返回的错误。检查顺序、幂等和落盘一并覆盖。

pub use super::LiveTurn;

mod common;
mod end;
mod idempotent;
mod isolation;
mod join;
mod limits;
mod live;
mod live_turns;
mod reopen;
mod sessions;
mod settings;
mod stop;
mod wake;

use common::*;
