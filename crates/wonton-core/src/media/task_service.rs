//! 任务状态机服务（ADR-0113 第 3 节）：合法转移、退避计时、终态不可逆。
//!
//! 只包状态机：读任务、按规则改状态、带状态比较落库。HTTP、工具、事件和提供方调用在外面。
//! 退避按 [`Backoff`](wonton_protocol::media::Backoff) 表走，到点后由调用方拿 [`TaskService::due`] 的结果
//! 重新执行。
//!
//! 生产里 `clock` 用 [`unix_now`]，`due` 也传同一个时钟的当前值；混用别的时钟会让退避错位。

mod control;
mod due;
mod enqueue;
mod error;
mod failure;
mod state;
#[cfg(test)]
mod tests;

pub use error::TaskServiceError;
pub use state::{TaskService, unix_now};
