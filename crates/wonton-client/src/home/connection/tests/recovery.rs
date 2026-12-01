//! 恢复提示：只在主人看得见的断开之后开 4 秒窗口，回前台重新计时并报断开时长。

use std::time::{Duration, Instant};

use wonton_protocol::{ConnectionCheck, ConnectionNotice, HomeStatus};

use super::super::*;
use super::common::*;

/// 断开又连上：主人看得见的断开（期间提示过一句）恢复后开 4 秒的窗口，连着时的心跳重算不延长
/// 也不提前关掉它；到点翻回去，再断开马上收掉。
#[test]
fn the_recovery_feedback_lasts_four_seconds_and_stops_at_the_next_outage() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let at = |seconds| start + Duration::from_secs(seconds);
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    // 断开期间提示过一句（publish 每秒重算一次）：这一次恢复才算“看得见”。
    assert_eq!(
        tracker.notice(&DOWN, at(3)),
        Some(ConnectionNotice::Connecting)
    );

    // 连上：窗口开着，期间每秒一次的连着重算不动它。
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, at(10));
    assert!(tracker.just_recovered(&None, at(10)));
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, at(11));
    assert!(tracker.just_recovered(&None, at(11)));
    // 窗口里有“更新中”就不显示恢复：壳只按核心给的画。
    assert!(!tracker.just_recovered(&Some(ConnectionNotice::Updating), at(11)));
    // 到点要有一次重算把提示翻回去：剩下的窗口不到一秒时，tick 提前到窗口结束。
    assert_eq!(
        tracker.next_tick(true, at(11)),
        Some(Duration::from_secs(1))
    );
    assert_eq!(
        tracker.next_tick(true, at(13) + Duration::from_millis(500)),
        Some(Duration::from_millis(500))
    );

    // 到点翻回去；再断开（这次也提示过一句）马上收掉，连上又开一个新窗口。
    assert!(!tracker.just_recovered(&None, at(14)));
    assert!(!tracker.just_recovered(&None, at(15)));
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, at(16));
    assert_eq!(
        tracker.next_tick(true, at(16)),
        Some(Duration::from_secs(1))
    );
    assert_eq!(
        tracker.notice(&DOWN, at(19)),
        Some(ConnectionNotice::Connecting)
    );
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, at(20));
    assert!(tracker.just_recovered(&None, at(20)));
}

/// 一直连着（没有断开过）就谈不上恢复：每秒的心跳重算不开窗口。宽限内（两秒）就回来的抖动
/// 没提示过一句，恢复也不提示。
#[test]
fn a_connection_that_never_dropped_visibly_shows_no_recovery() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, start);
    assert!(!tracker.just_recovered(&None, start));
    tracker.observe(
        &HomeStatus::Connected,
        ConnectionCheck::Ok,
        0,
        start + Duration::from_secs(1),
    );
    assert!(!tracker.just_recovered(&None, start + Duration::from_secs(1)));

    // 一秒的抖动：期间提示是空（宽限挡住），连上后不开窗口。
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    assert_eq!(
        tracker.notice(&DOWN, start + Duration::from_millis(500)),
        None
    );
    tracker.observe(
        &HomeStatus::Connected,
        ConnectionCheck::Ok,
        0,
        start + Duration::from_secs(1),
    );
    assert!(!tracker.just_recovered(&None, start + Duration::from_secs(1)));
}

#[test]
fn coming_back_restarts_the_clock_and_recovery_reports_the_outage() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    let back = start + Duration::from_secs(600);
    tracker.foregrounded(back);
    assert_eq!(tracker.notice(&DOWN, back), None);
    // 回前台后的新失败如实显示，不能沿用旧的重试进度。
    assert_eq!(
        after(&mut tracker, back, 4, 1),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );
    let recovered = back + Duration::from_secs(5);
    assert_eq!(
        tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, recovered),
        Some(Recovery {
            outage: Duration::from_secs(5),
            trigger: "foreground",
        })
    );
}
