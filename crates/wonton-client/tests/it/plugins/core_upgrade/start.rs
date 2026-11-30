//! 发起带确认过的摘要、只在拉取时可以取消；被拒保留原因并显示新版本。

use super::*;

#[tokio::test]
async fn upgrading_sends_the_confirmed_digest_and_can_be_cancelled_only_while_pulling() {
    let rig = Rig::new().await;
    reports(&rig, &idle(offer(NEW)));
    rig.connected().await;
    rig.wait_for(|view| view.core_upgrade.offer.is_some()).await;

    let pulling = in_progress(CoreUpgradePhase::Pulling, 600);
    reports(&rig, &pulling);
    rig.core.answer_always(Method::POST, PATH, ok(&pulling));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::StartCoreUpgrade {
                digest: NEW.to_owned(),
            },
        })
        .unwrap();
    let view = stage(&rig.app, |stage| {
        matches!(
            stage,
            CoreUpgradeStage::InProgress {
                can_cancel: true,
                ..
            }
        )
    })
    .await;
    assert_eq!(view.core_upgrade.offer, None, "在升级时不能再发起");
    let sent = &rig.core.seen(&Method::POST, PATH)[0];
    assert_eq!(sent.body, format!(r#"{{"digest":"{NEW}"}}"#));

    rig.core.answer(
        Method::DELETE,
        PATH,
        core_error(409, "too_late", "已经开始动东西了"),
    );
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::CancelCoreUpgrade,
        })
        .unwrap();
    let view = rig
        .wait_for(|view| view.core_upgrade.problem.is_some())
        .await;
    assert_eq!(
        view.core_upgrade.problem.unwrap().reason,
        CoreUpgradeFailure::TooLate
    );

    reports(&rig, &in_progress(CoreUpgradePhase::Other, 600));
    stage(&rig.app, |stage| {
        matches!(
            stage,
            CoreUpgradeStage::InProgress {
                phase: CoreUpgradePhase::Other,
                can_cancel: false,
            }
        )
    })
    .await;
}

#[tokio::test]
async fn a_refused_upgrade_keeps_the_reason_and_shows_the_new_version() {
    let rig = Rig::new().await;
    reports(&rig, &idle(offer(OLD)));
    rig.connected().await;
    rig.wait_for(|view| view.core_upgrade.offer.is_some()).await;

    reports(&rig, &idle(offer(NEW)));
    rig.core.answer(
        Method::POST,
        PATH,
        core_error(409, "changed", "渠道上的版本变了"),
    );
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::StartCoreUpgrade {
                digest: OLD.to_owned(),
            },
        })
        .unwrap();
    let view = rig
        .wait_for(|view| view.core_upgrade.problem.is_some())
        .await
        .core_upgrade;
    assert_eq!(view.problem.unwrap().reason, CoreUpgradeFailure::Changed);
    assert_eq!(view.offer.unwrap().digest, NEW);
}
