use std::path::Path;
use std::time::{Duration, Instant};

use wonton_protocol::{AppLockTimeout, CoreError};

use super::link::{AppLockLink, LOCKED_FILE};
use super::state::{SETTINGS_FILE, wall_ms};

/// 测试里不真的等宽限：把退到后台的时刻往前挪，再走一次到点判定。
fn backdate(link: &AppLockLink, elapsed: Duration) {
    let mut state = link.state();
    state.backgrounded_at = Some(Instant::now() - elapsed);
    let epoch = state.epoch;
    drop(state);
    link.lock_if_due(epoch);
}

#[test]
fn a_missing_file_starts_unlocked() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    let view = link.view();
    assert!(!view.enabled);
    assert!(!view.locked);
    assert_eq!(view.timeout, AppLockTimeout::Immediate);
    assert!(view.problem.is_none());
}

#[test]
fn a_cold_start_with_the_lock_on_is_locked() {
    let dir = tempfile::tempdir().unwrap();
    AppLockLink::new(dir.path())
        .set(true, AppLockTimeout::FiveMinutes)
        .unwrap();
    let reopened = AppLockLink::new(dir.path());
    assert!(reopened.view().locked);
    assert!(reopened.is_locked());
}

#[test]
fn a_damaged_file_reports_and_stays_off() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(SETTINGS_FILE), b"{").unwrap();
    let link = AppLockLink::new(dir.path());
    let view = link.view();
    assert!(!view.enabled);
    assert!(!view.locked);
    assert!(view.problem.is_some());
}

#[test]
fn the_immediate_timeout_locks_on_the_way_to_the_background() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::Immediate).unwrap();
    link.unlock();
    link.backgrounded(None);
    assert!(link.view().locked);
}

#[test]
fn no_background_no_lock() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::OneMinute).unwrap();
    link.unlock();
    link.foregrounded();
    assert!(!link.view().locked);
}

#[test]
fn the_grace_expires_after_the_chosen_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::OneMinute).unwrap();
    link.unlock();
    link.backgrounded(None);
    backdate(&link, Duration::from_secs(30));
    assert!(!link.is_locked(), "还没到一分钟");
    backdate(&link, Duration::from_secs(61));
    assert!(link.is_locked());
}

#[test]
fn coming_back_within_the_grace_stays_unlocked() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::FiveMinutes).unwrap();
    link.unlock();
    link.backgrounded(None);
    backdate(&link, Duration::from_secs(120));
    link.foregrounded();
    assert!(!link.view().locked);
}

#[test]
fn coming_back_after_the_grace_locks() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::OneMinute).unwrap();
    link.unlock();
    link.backgrounded(None);
    backdate(&link, Duration::from_secs(61));
    link.foregrounded();
    assert!(link.view().locked);
}

#[test]
fn unlocking_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::Immediate).unwrap();
    link.backgrounded(None);
    assert!(link.view().locked);
    link.unlock();
    link.unlock();
    assert!(!link.view().locked);
}

#[test]
fn turning_the_lock_off_releases_and_turning_it_on_does_not_lock_under_the_finger() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::Immediate).unwrap();
    assert!(!link.view().locked, "主人就在设置页里");
    link.backgrounded(None);
    assert!(link.view().locked);
    link.set(false, AppLockTimeout::Immediate).unwrap();
    assert!(!link.view().locked);
}

#[test]
fn a_failed_write_keeps_the_old_settings() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(SETTINGS_FILE)).unwrap();
    let link = AppLockLink::new(dir.path());
    let before = link.view();
    assert!(matches!(
        link.set(true, AppLockTimeout::FiveMinutes),
        Err(CoreError::Storage { .. })
    ));
    assert_eq!(link.view(), before);
}

/// 通知扩展按这个文件决定露不露内容，锁没锁必须和它一致。
fn marker(dir: &Path) -> bool {
    let bytes = std::fs::read(dir.join(LOCKED_FILE)).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["locked"].as_bool().unwrap()
}

#[test]
fn a_fresh_install_marks_the_lock_as_open() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    assert!(!marker(dir.path()));
    link.set(true, AppLockTimeout::Immediate).unwrap();
    assert!(!marker(dir.path()), "主人就在设置页里");
    link.backgrounded(None);
    assert!(marker(dir.path()));
    link.unlock();
    assert!(!marker(dir.path()));
}

/// 宽限没走完时标记带截止时刻：扩展不等定时器也能自己判到点。
#[test]
fn a_grace_marker_carries_its_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let link = AppLockLink::new(dir.path());
    link.set(true, AppLockTimeout::FiveMinutes).unwrap();
    link.unlock();
    link.backgrounded(None);
    let read = || -> serde_json::Value {
        let bytes = std::fs::read(dir.path().join(LOCKED_FILE)).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    };
    let value = read();
    assert_eq!(value["locked"], false);
    let due = value["locks_at_ms"].as_u64().unwrap();
    // 距现在正好是剩下的五分钟宽限（毫秒）；窗口收紧能抓住单位写错。
    let remaining = due.saturating_sub(wall_ms());
    assert!(
        (4 * 60_000..=5 * 60_000 + 5_000).contains(&remaining),
        "截止时刻应落在五分钟宽限里，实际 {remaining} 毫秒"
    );
    // 回到前台就不再等锁，截止时刻清掉。
    link.foregrounded();
    let value = read();
    assert_eq!(value["locked"], false);
    assert_eq!(value["locks_at_ms"].as_u64(), Some(u64::MAX));
}

#[test]
fn a_cold_start_with_the_lock_on_marks_it_before_anyone_subscribes() {
    let dir = tempfile::tempdir().unwrap();
    AppLockLink::new(dir.path())
        .set(true, AppLockTimeout::FiveMinutes)
        .unwrap();
    let reopened = AppLockLink::new(dir.path());
    assert!(reopened.view().locked);
    assert!(marker(dir.path()));
}
