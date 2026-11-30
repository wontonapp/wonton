//! 重开 App 接着升级中的状态；从没见过这次升级的设备不猜成败。

use super::*;

#[tokio::test]
async fn an_app_killed_during_an_upgrade_picks_it_up_again() {
    let mut rig = Rig::new().await;
    reports(&rig, &in_progress(CoreUpgradePhase::Starting, 600));
    rig.connected().await;
    stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::InProgress { .. })
    })
    .await;
    unreachable(&rig);

    rig.reopen();
    let view = rig.app.plugins().core_upgrade;
    assert_eq!(view.stage, CoreUpgradeStage::Reconnecting);
    assert!(view.status.is_some(), "连上之前也知道在升到哪个版本");

    let mut done = run(CoreUpgradeRunState::Completed);
    done.current = version(NEW);
    reports(&rig, &done);
    stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::Completed { .. })
    })
    .await;
}

#[tokio::test]
async fn a_device_that_never_saw_an_upgrade_does_not_guess() {
    let rig = Rig::new().await;
    unreachable(&rig);
    rig.connected().await;
    let view = rig
        .wait_for(|view| view.core_upgrade.problem.is_some())
        .await;
    assert_eq!(view.core_upgrade.stage, CoreUpgradeStage::Idle);
    assert_eq!(
        view.core_upgrade.problem.unwrap().reason,
        CoreUpgradeFailure::TransportUnavailable
    );
}
