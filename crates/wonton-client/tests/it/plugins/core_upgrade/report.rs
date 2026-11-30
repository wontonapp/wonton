//! 只有核心明确报完成才算成功；新核心的第一次检查不用碰页面就会刷新。

use super::*;

#[tokio::test]
async fn only_an_explicit_report_counts_as_success() {
    let rig = Rig::new().await;
    rig.connected().await;

    let mut finished = run(CoreUpgradeRunState::Completed);
    let uncertain = |stage: &CoreUpgradeStage| matches!(stage, CoreUpgradeStage::Uncertain { .. });

    let cases: [(CoreUpgradeStatus, Wanted); 8] = [
        (finished.clone(), uncertain),
        (run(CoreUpgradeRunState::Other), uncertain),
        (
            run(CoreUpgradeRunState::Unknown {
                problem: problem(CoreUpgradeFailure::UpdaterFailed),
            }),
            uncertain,
        ),
        (
            run(CoreUpgradeRunState::RollbackFailed {
                problem: problem(CoreUpgradeFailure::TimedOut),
            }),
            uncertain,
        ),
        (
            run(CoreUpgradeRunState::Unresolved {
                problem: problem(CoreUpgradeFailure::Crashed),
            }),
            uncertain,
        ),
        (
            run(CoreUpgradeRunState::Failed {
                problem: problem(CoreUpgradeFailure::NoSpace),
            }),
            |stage| matches!(stage, CoreUpgradeStage::Failed { .. }),
        ),
        (run(CoreUpgradeRunState::Canceled), |stage| {
            *stage == CoreUpgradeStage::Canceled
        }),
        (
            {
                finished.current = version(NEW);
                finished
            },
            |stage| matches!(stage, CoreUpgradeStage::Completed { .. }),
        ),
    ];
    for (status, wanted) in cases {
        reports(&rig, &status);
        rig.app
            .dispatch(Action::Plugins {
                action: wonton_protocol::PluginAction::RefreshCoreUpgrade { manual: false },
            })
            .unwrap();
        // 上一轮的结果可能和这一轮一样是“不确定”，要等这一轮的状态到了再看。
        rig.wait_for(|view| {
            view.core_upgrade.status.as_ref() == Some(&status) && wanted(&view.core_upgrade.stage)
        })
        .await;
    }
}

#[tokio::test]
async fn the_new_core_first_check_shows_up_without_touching_the_page() {
    let rig = Rig::new().await;
    let mut done = run(CoreUpgradeRunState::Completed);
    done.current = version(NEW);
    done.check = CoreUpgradeCheck::NotChecked;
    reports(&rig, &done);
    rig.connected().await;
    stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::Completed { .. })
    })
    .await;

    done.check = CoreUpgradeCheck::UpToDate;
    reports(&rig, &done);
    rig.wait_for(|view| {
        view.core_upgrade
            .status
            .as_ref()
            .is_some_and(|status| status.check == CoreUpgradeCheck::UpToDate)
    })
    .await;
}
