//! 宽限过后才提示；短暂抖动不提示，久了的说法按中继是否连得上区分。

use std::time::{Duration, Instant};

use wonton_protocol::{ConnectionCheck, ConnectionNotice, HomeStatus};

use super::super::*;
use super::common::*;

#[test]
fn a_blip_shows_nothing_and_a_long_outage_says_the_server_seems_offline() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    assert_eq!(after(&mut tracker, start, 1, 0), None);
    assert_eq!(
        after(&mut tracker, start, 3, 0),
        Some(ConnectionNotice::Connecting)
    );
    assert_eq!(
        after(&mut tracker, start, 29, 0),
        Some(ConnectionNotice::Connecting)
    );
    assert_eq!(
        after(&mut tracker, start, 30, 0),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );
}

#[test]
fn a_long_outage_without_the_relay_does_not_blame_the_server() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Failing, 0, start);
    assert_eq!(
        after(&mut tracker, start, 30, 0),
        Some(ConnectionNotice::Unreachable { retrying: false })
    );
}

#[test]
fn the_first_failed_dial_shows_after_the_grace() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Failing, 1, start);

    // 宽限在前：换网时建连立即失败很常见，0.5 秒还不能闪“连不上”。
    let half = start + Duration::from_millis(500);
    tracker.observe(&DOWN, ConnectionCheck::Failing, 1, half);
    assert_eq!(tracker.notice(&DOWN, half), None);
    assert_eq!(after(&mut tracker, start, 1, 1), None);
    assert_eq!(
        after(&mut tracker, start, 3, 1),
        Some(ConnectionNotice::Unreachable { retrying: false })
    );

    // 连得上中继时，怪家里的服务器。
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Ok, 1, start);
    assert_eq!(
        after(&mut tracker, start, 3, 1),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );
}

#[test]
fn a_new_round_does_not_inherit_the_previous_failures() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Ok, 1, start);
    assert_eq!(
        after(&mut tracker, start, 3, 1),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );

    // 连上了又断开：新一轮还没失败过，先是宽限，然后才是“连接中”。
    tracker.observe(
        &HomeStatus::Connected,
        ConnectionCheck::Ok,
        0,
        start + Duration::from_secs(10),
    );
    let again = start + Duration::from_secs(20);
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, again);
    assert_eq!(tracker.notice(&DOWN, again), None);
    assert_eq!(
        after(&mut tracker, again, 3, 0),
        Some(ConnectionNotice::Connecting)
    );

    // 这一轮再失败，马上说连不上。
    assert_eq!(
        after(&mut tracker, again, 4, 1),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );
}

#[test]
fn a_relay_blip_does_not_change_the_sentence() {
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    let mut tracker = Tracker::default();
    let mut relay_says = |relay, seconds| {
        tracker.observe(&DOWN, relay, 0, at(seconds));
        tracker.notice(&DOWN, at(seconds))
    };
    let offline = Some(ConnectionNotice::ServerOffline { retrying: false });
    relay_says(ConnectionCheck::Ok, 0);
    assert_eq!(relay_says(ConnectionCheck::Failing, 31), offline);
    assert_eq!(relay_says(ConnectionCheck::Failing, 35), offline);
    assert_eq!(relay_says(ConnectionCheck::Ok, 36), offline);
    assert_eq!(relay_says(ConnectionCheck::Failing, 40), offline);
    assert_eq!(relay_says(ConnectionCheck::Failing, 49), offline);
    assert_eq!(
        relay_says(ConnectionCheck::Failing, 50),
        Some(ConnectionNotice::Unreachable { retrying: false })
    );
}
