//! 看门狗：反复崩溃的升级器加余量后改成 `no`；卡死 10 分钟以上就停掉，都写 `unknown`。

use std::time::Duration;

use wonton_protocol::CoreUpgradePhase as Phase;

use super::super::UPDATER_CONTAINER;
use super::super::state::{Outcome, WATCHDOG_MARGIN};
use super::common::*;

/// 反复崩溃的升级器：超过上限加余量后改成 `no`，它停下，核心写 `unknown`。
#[tokio::test]
async fn the_watchdog_stops_a_crash_looping_updater() {
    let s = scene();
    s.write_state(&in_progress(Phase::Starting, s.now()));
    s.updater(true, false);

    s.upgrades.supervise().await;
    assert!(
        !s.host.did("disable-restart wonton-updater"),
        "没到时限不动它"
    );

    s.host.advance(Duration::from_secs(40 * 60 + 1));
    s.upgrades.supervise().await;
    assert!(s.host.did("disable-restart wonton-updater"));
    assert_eq!(s.state().result, None, "还在运行就先不动它");

    s.updater(false, true);
    s.upgrades.supervise().await;
    assert_eq!(s.state().result, Some(Outcome::Unknown));
}

/// 再过 10 分钟还在运行，说明它卡死了：停掉它，写 `unknown`。
#[tokio::test]
async fn the_watchdog_stops_an_updater_that_hangs() {
    let s = scene();
    s.write_state(&in_progress(Phase::Starting, s.now()));
    s.updater(true, true);
    s.host.advance(
        Duration::from_secs(30 * 60) + WATCHDOG_MARGIN + WATCHDOG_MARGIN + Duration::from_secs(1),
    );

    s.upgrades.supervise().await;

    assert!(s.host.did(&format!("stop {UPDATER_CONTAINER}")));
    assert_eq!(s.state().result, Some(Outcome::Unknown));
    assert!(!s.frozen());
}
