//! 播放会话服务（ADR-0113 第 4 节）：一人一条活动会话，位置按秒节流。
//!
//! 只包服务端事实源：起播、接管、控制、位置、停止，和每人一条的队列。HTTP、事件和提供方调用在外面；旧设备收到
//! 被接管的事件由调用方拿 [`SessionService::start`] 的第二个返回值去发。
//!
//! 所有写都带读到的版本比较落库，落不上就重读；两人同时起播只有一个能成为活动会话（库里另有一条
//! 同一人只能一条活动会话的唯一索引兜底）。
//!
//! 生产里 `clock` 用 [`unix_now_ms`]，`progress` 的 `wall_clock` 要跟它是同一个钟（都是 Unix 毫秒）；
//! 混用别的钟会让节流错位。

mod control;
mod error;
mod plan;
mod position;
mod queue;
mod start;
mod state;
mod stop;
mod takeover;
#[cfg(test)]
mod tests;

pub use control::Step;
pub use error::SessionServiceError;
pub use queue::QueueChanged;
pub use state::{SessionService, unix_now_ms};
