//! 设备网络：没网就说等着，恢复后的失败不追溯到没网期间。

use std::time::{Duration, Instant};

use wonton_protocol::{ConnectionCheck, ConnectionNotice, DeviceNetwork, HomeStatus};

use super::super::*;
use super::common::*;

#[test]
fn no_network_says_so_however_long_it_lasts() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.network_changed(DeviceNetwork::None, start);
    tracker.observe(&DOWN, ConnectionCheck::Failing, 0, start);
    assert_eq!(
        after(&mut tracker, start, 0, 0),
        Some(ConnectionNotice::WaitingForNetwork)
    );
    assert_eq!(
        after(&mut tracker, start, 300, 0),
        Some(ConnectionNotice::WaitingForNetwork)
    );
}

#[test]
fn a_returning_network_does_not_blame_the_server_for_the_time_without_it() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.network_changed(DeviceNetwork::None, start);
    tracker.observe(&DOWN, ConnectionCheck::Ok, 0, start);
    let back = start + Duration::from_secs(300);
    tracker.network_changed(DeviceNetwork::Wifi, back);
    assert_eq!(tracker.notice(&DOWN, back), None);
    assert_eq!(
        after(&mut tracker, back, 3, 0),
        Some(ConnectionNotice::Connecting)
    );

    // 没网期间一直在失败，也不把那些失败算到恢复后的这一轮：恢复后再失败一次才重新说连不上。
    let mut tracker = Tracker::default();
    tracker.network_changed(DeviceNetwork::None, start);
    assert_eq!(
        after(&mut tracker, start, 60, 1),
        Some(ConnectionNotice::WaitingForNetwork)
    );
    assert_eq!(
        after(&mut tracker, start, 120, 2),
        Some(ConnectionNotice::WaitingForNetwork)
    );
    tracker.network_changed(DeviceNetwork::Wifi, back);
    tracker.observe(&DOWN, ConnectionCheck::Ok, 2, back);
    assert_eq!(tracker.notice(&DOWN, back), None);
    assert_eq!(
        after(&mut tracker, back, 3, 2),
        Some(ConnectionNotice::Connecting)
    );
    assert_eq!(
        after(&mut tracker, back, 4, 3),
        Some(ConnectionNotice::ServerOffline { retrying: false })
    );
}

#[test]
fn a_live_connection_wins_over_what_the_system_says() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.network_changed(DeviceNetwork::None, start);
    tracker.observe(&HomeStatus::Connected, ConnectionCheck::Ok, 0, start);
    assert_eq!(tracker.notice(&HomeStatus::Connected, start), None);
}
