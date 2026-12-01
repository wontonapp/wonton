//! 中继拒绝令牌；中继恢复后回到普通说法；设备被拒立即说。

use std::time::{Duration, Instant};

use wonton_protocol::{ConnectionCheck, ConnectionNotice};

use super::super::*;
use super::common::*;

/// 中继拒绝令牌：不用等建连失败，过了宽限就说；重试期间按钮照常转圈。
#[test]
fn a_rejected_relay_is_named_after_the_grace_and_replaces_unreachable() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Rejected, 0, start);
    assert_eq!(after(&mut tracker, start, 1, 0), None);
    assert_eq!(
        after(&mut tracker, start, 3, 0),
        Some(ConnectionNotice::RelayRejected { retrying: false })
    );

    // 建连已经失败过、30 秒也过了，仍然是这一种说法，不会被“连不上”盖掉。
    assert_eq!(
        after(&mut tracker, start, 31, 1),
        Some(ConnectionNotice::RelayRejected { retrying: false })
    );
    tracker.retry_started(start + Duration::from_secs(31));
    assert_eq!(
        tracker.notice(&DOWN, start + Duration::from_secs(31)),
        Some(ConnectionNotice::RelayRejected { retrying: true })
    );
}

/// 中继连上了、令牌也对了：回到普通说法。
#[test]
fn a_recovered_relay_clears_the_rejection() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Rejected, 1, start);
    assert_eq!(
        after(&mut tracker, start, 3, 1),
        Some(ConnectionNotice::RelayRejected { retrying: false })
    );
    // 中继掉线有 10 秒宽限，这里直接喂够久的恢复。
    tracker.observe(
        &DOWN,
        ConnectionCheck::Ok,
        1,
        start + Duration::from_secs(4),
    );
    tracker.observe(
        &DOWN,
        ConnectionCheck::Ok,
        1,
        start + Duration::from_secs(20),
    );
    assert_eq!(
        after(&mut tracker, start, 21, 1),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );
}

#[test]
fn a_rejected_device_is_told_at_once() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&rejected(), ConnectionCheck::Ok, 0, start);
    assert_eq!(
        tracker.notice(&rejected(), start),
        Some(ConnectionNotice::DeviceRejected)
    );
}
