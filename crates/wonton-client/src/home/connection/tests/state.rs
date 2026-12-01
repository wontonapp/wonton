//! “更新中”只在连着时显示；失败在重试期间仍算已知不通，连上或回前台后不算。

use std::time::Instant;

use wonton_protocol::{ConnectionCheck, ConnectionNotice, HomeFailure, HomeStatus};

use super::super::*;
use super::common::*;

#[test]
fn catching_up_shows_only_while_connected() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.set_catching_up(true);
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, start);
    assert_eq!(
        tracker.notice(&HomeStatus::Connected, start),
        Some(ConnectionNotice::Updating)
    );
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    assert_eq!(
        after(&mut tracker, start, 3, 0),
        Some(ConnectionNotice::Connecting)
    );
}

/// 断开后自动重试回到“连接中”，连接仍算已知不通；连上、回前台后不再算。
#[test]
fn a_failure_is_remembered_while_retrying_until_connected() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&HomeStatus::Connecting, ConnectionCheck::Ok, 0, start);
    assert_eq!(tracker.known_failure(), None, "第一次建连还没失败过");
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    tracker.observe(&HomeStatus::Connecting, ConnectionCheck::Ok, 1, start);
    assert_eq!(
        tracker.known_failure(),
        Some(HomeFailure::TransportUnavailable)
    );
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, start);
    assert_eq!(tracker.known_failure(), None);
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    tracker.foregrounded(start);
    assert_eq!(tracker.known_failure(), None, "回前台先给新一轮建连机会");
}

/// 断开紧接着重拨，状态从“已连接”直接看到“连接中”：断开次数涨了，照样算已知不通。
#[test]
fn a_drop_seen_only_as_connecting_is_still_a_known_failure() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe_drops(0, None, true);
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, start);
    let transport = Some(HomeFailure::TransportUnavailable);
    tracker.observe_drops(1, transport, false);
    tracker.observe(&HomeStatus::Connecting, ConnectionCheck::Ok, 0, start);
    assert_eq!(tracker.known_failure(), transport);
    tracker.observe_drops(1, transport, true);
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, start);
    tracker.observe_drops(1, transport, false);
    tracker.observe(&HomeStatus::Connecting, ConnectionCheck::Ok, 0, start);
    assert_eq!(tracker.known_failure(), None, "次数没涨：不是新的断开");
}
