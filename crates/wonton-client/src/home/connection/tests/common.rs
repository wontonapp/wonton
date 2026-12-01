//! 各用例共用的夹具：断开状态、被拒状态和“断开若干秒后”的提示。

use std::time::{Duration, Instant};

use wonton_protocol::{ConnectionNotice, HomeFailure, HomeStatus};

use super::super::*;

pub(super) const DOWN: HomeStatus = HomeStatus::Disconnected {
    reason: HomeFailure::TransportUnavailable,
    message: String::new(),
};

pub(super) fn rejected() -> HomeStatus {
    HomeStatus::Disconnected {
        reason: HomeFailure::Unauthorized,
        message: String::new(),
    }
}

/// 从 `start` 开始断开，`seconds` 秒、客户端报 `failures` 次建连失败之后的提示。
pub(super) fn after(
    tracker: &mut Tracker,
    start: Instant,
    seconds: u64,
    failures: u32,
) -> Option<ConnectionNotice> {
    let now = start + Duration::from_secs(seconds);
    tracker.observe(&DOWN, tracker.relay, failures, now);
    tracker.notice(&DOWN, now)
}
