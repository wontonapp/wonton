//! 看住升级器：新核心在观察期里启动就冻结插件；没有结果的升级期间不查新版本；升级器没了写 `unknown`；升级器写的结果不被盖掉。

use std::sync::Arc;
use std::time::Duration;

use wonton_protocol::{
    CoreUpgradeCheck, CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase, CoreUpgradeRunState,
};

use super::super::backup;
use super::super::service::Upgrades;
use super::super::state::Outcome;
use super::common::*;

/// 新核心在观察期里启动：冻结插件，等到结果才放行。
#[tokio::test]
async fn a_core_restarted_during_an_upgrade_stays_frozen_until_there_is_a_result() {
    let s = scene();
    s.write_state(&in_progress(Phase::Observing, s.now()));
    s.updater(true, false);
    let restarted = Arc::new(Upgrades::new(config(&s.layout), s.host.clone()));
    let frozen = restarted.frozen();
    assert!(*frozen.borrow());

    let status = restarted.status(&langs()).await.unwrap();
    assert!(matches!(
        status.run.unwrap().state,
        CoreUpgradeRunState::InProgress {
            phase: Phase::Observing,
            ..
        }
    ));
    restarted.supervise().await;
    assert!(*frozen.borrow());

    let mut ended = s.state();
    ended.result = Some(Outcome::Completed);
    s.write_state(&ended);
    restarted.supervise().await;
    assert!(!*frozen.borrow());
    tokio::time::timeout(Duration::from_secs(5), restarted.wait_released())
        .await
        .unwrap();
}

/// 没有结束的升级时不查新版本；写下结果后恢复。
#[tokio::test]
async fn no_background_check_while_an_upgrade_is_running() {
    let s = scene();
    s.write_state(&in_progress(Phase::Pulling, s.now()));
    s.updater(true, false);
    s.upgrades.trigger_check(false);
    tokio::task::yield_now().await;
    assert_eq!(
        s.upgrades.status(&langs()).await.unwrap().check,
        CoreUpgradeCheck::NotChecked
    );

    let mut ended = s.state();
    ended.result = Some(Outcome::Failed);
    s.write_state(&ended);
    s.upgrades.trigger_check(false);
    assert_eq!(
        s.upgrades.status(&langs()).await.unwrap().check,
        CoreUpgradeCheck::Checking
    );
}

/// 容器不存在，或者已退出而且重启策略是 `no`：升级器不在了，写 `unknown`，备份留着，放行。
#[tokio::test]
async fn an_updater_that_is_gone_ends_as_unknown_and_keeps_the_backup() {
    for container in [None, Some(false)] {
        let s = scene();
        let dir = backup::create_dir(&s.layout, "sha256:old", "u1").unwrap();
        let mut state = in_progress(Phase::Starting, s.now());
        state.backup_dir = Some(dir);
        s.write_state(&state);
        if container.is_some() {
            s.updater(false, true);
        }

        s.upgrades.supervise().await;

        let end = s.state();
        assert_eq!(end.result, Some(Outcome::Unknown));
        assert_eq!(end.problem.unwrap().reason, Failure::UpdaterFailed);
        assert!(!s.frozen());
        assert!(backup::deletable(&s.layout).unwrap().0.is_empty());
    }
}

/// 容器在就是升级中：宿主刚重启时它可能还没被 Docker 拉起来。
#[tokio::test]
async fn an_exited_updater_that_docker_will_restart_is_still_upgrading() {
    let s = scene();
    s.write_state(&in_progress(Phase::Starting, s.now()));
    s.updater(false, false);
    s.upgrades.supervise().await;
    assert_eq!(s.state().result, None);
    assert!(s.frozen());
}

/// 升级器先写结果再退出：核心查完容器后重读，盖不掉它写的结果。
#[tokio::test]
async fn a_result_written_by_the_updater_is_never_overwritten() {
    let s = scene();
    let mut state = in_progress(Phase::Observing, s.now());
    state.result = Some(Outcome::Completed);
    s.write_state(&state);
    s.upgrades.supervise().await;
    assert_eq!(s.state().result, Some(Outcome::Completed));
}
