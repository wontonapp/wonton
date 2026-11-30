//! 超过总时限：动过的回滚；还在备份时只是把旧版本起回原样并报 `failed`。

use std::time::Duration;

use wonton_protocol::{CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase};

use super::super::fake_host::{NEW, OLD};
use super::super::state::{Outcome, WINDOW_LIMIT};
use super::common::*;

/// 超过总时限：动过的回滚。
#[tokio::test]
async fn running_out_of_the_window_rolls_back() {
    let s = scene();
    s.host.world().stall_at = Some(format!("up {NEW}"));
    s.run_until_killed().await;
    s.host.advance(WINDOW_LIMIT + Duration::from_secs(1));
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RolledBack));
    assert_eq!(end.problem.unwrap().reason, Failure::TimedOut);
    assert_eq!(s.env_image(), OLD);
}

/// 备份失败时还没改东西：启动回原样，`failed`。
#[tokio::test]
async fn a_window_that_runs_out_while_backing_up_restarts_the_old_version() {
    let s = scene();
    s.host.world().stall_at = Some("stop wonton-core".to_owned());
    s.run_until_killed().await;
    assert_eq!(s.state().phase, Phase::BackingUp);
    s.host.advance(WINDOW_LIMIT + Duration::from_secs(1));
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::Failed));
    assert_eq!(end.problem.unwrap().reason, Failure::TimedOut);
    assert!(s.host.did(&format!("up {OLD}")));
    assert_eq!(s.env_image(), OLD);
}
