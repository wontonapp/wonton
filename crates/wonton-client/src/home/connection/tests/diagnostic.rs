//! 重试进度和诊断时限：新一次建连清掉上一次的结论，直到它结束或到诊断窗口。

use std::time::{Duration, Instant};

use wonton_protocol::{ConnectionCheck, ConnectionNotice, HomeStatus};

use super::super::timing::RETRY_SPIN;
use super::super::*;
use super::common::*;

#[test]
fn retry_progress_ends_after_failure_or_at_the_diagnostic_deadline() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.observe(&DOWN, ConnectionCheck::Ok, 1, start);
    let clicked = start + Duration::from_secs(40);
    tracker.retry_started(clicked);
    let progress = Some(ConnectionNotice::ServerOffline { retrying: true });
    let failure = Some(ConnectionNotice::ServerOffline { retrying: false });
    assert_eq!(tracker.notice(&DOWN, clicked), progress);
    tracker.retry_finished();
    assert_eq!(
        tracker.notice(&DOWN, clicked + RETRY_SPIN - Duration::from_nanos(1)),
        progress
    );
    assert_eq!(tracker.notice(&DOWN, clicked + RETRY_SPIN), failure);

    tracker.retry_started(clicked);
    assert_eq!(
        tracker.notice(&DOWN, clicked + LONG_OUTAGE - Duration::from_nanos(1)),
        progress
    );
    assert_eq!(tracker.notice(&DOWN, clicked + LONG_OUTAGE), failure);
    tracker.retry_started(clicked + LONG_OUTAGE);
    assert_eq!(tracker.notice(&DOWN, clicked + LONG_OUTAGE), progress);
}

#[test]
fn a_new_dial_clears_the_previous_offline_conclusion_until_it_finishes_or_times_out() {
    let start = Instant::now();
    for relay in [ConnectionCheck::Ok, ConnectionCheck::Failing] {
        let mut tracker = Tracker::default();
        tracker.observe(&DOWN, relay, 1, start);
        let retry = start + Duration::from_secs(40);
        let failure = tracker.notice(&DOWN, retry);
        assert!(matches!(
            failure,
            Some(
                ConnectionNotice::ServerOffline { retrying: false }
                    | ConnectionNotice::Unreachable { retrying: false }
            )
        ));

        tracker.observe(&HomeStatus::Connecting, relay, 1, retry);
        assert_eq!(
            tracker.notice(&HomeStatus::Connecting, retry),
            Some(ConnectionNotice::Connecting)
        );
        let boundary = retry + LONG_OUTAGE;
        tracker.observe(
            &HomeStatus::Connecting,
            relay,
            1,
            boundary - Duration::from_nanos(1),
        );
        assert_eq!(
            tracker.notice(&HomeStatus::Connecting, boundary - Duration::from_nanos(1)),
            Some(ConnectionNotice::Connecting)
        );
        tracker.observe(&HomeStatus::Connecting, relay, 1, boundary);
        assert_eq!(tracker.notice(&HomeStatus::Connecting, boundary), failure);

        tracker.observe(&DOWN, relay, 2, boundary);
        assert_eq!(tracker.notice(&DOWN, boundary), failure);
        tracker.observe(&HomeStatus::Connecting, relay, 2, boundary);
        assert_eq!(
            tracker.notice(&HomeStatus::Connecting, boundary),
            Some(ConnectionNotice::Connecting)
        );
        tracker.observe(&HomeStatus::Connected, relay, 0, boundary);
        assert_eq!(tracker.notice(&HomeStatus::Connected, boundary), None);
    }
}

#[test]
fn a_server_that_connects_but_never_answers_is_named_after_the_diagnostic_window() {
    // 建连每次都成功（失败次数一直是 0），探活 8 秒没有回应就断开、马上重拨：一轮约 9 秒。
    let start = Instant::now();
    for (relay, named) in [
        (
            ConnectionCheck::Ok,
            ConnectionNotice::ServerOffline { retrying: false },
        ),
        (
            ConnectionCheck::Failing,
            ConnectionNotice::Unreachable { retrying: false },
        ),
    ] {
        let mut tracker = Tracker::default();
        let mut at = |status: &HomeStatus, millis: u64| {
            let now = start + Duration::from_millis(millis);
            tracker.observe(status, relay, 0, now);
            tracker.notice(status, now)
        };
        at(&HomeStatus::Connecting, 0);
        let mut seen = Vec::new();
        for round in 0..8 {
            let dialed = round * 9_000;
            seen.push((dialed + 3_000, at(&HomeStatus::Connecting, dialed + 3_000)));
            seen.push((dialed + 8_000, at(&DOWN, dialed + 8_000)));
        }
        for (millis, notice) in seen {
            let expected = if millis < 30_000 {
                ConnectionNotice::Connecting
            } else {
                named
            };
            assert_eq!(notice, Some(expected), "{millis} ms");
        }

        // 服务器终于回应了：恢复如常。
        assert_eq!(at(&HomeStatus::Connected, 80_000), None);
    }
}
