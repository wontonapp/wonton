//! 要主人拿主意的升级：权限变多、勾选想接上的应用；关掉确认不丢未决的批次决定。

use super::*;

#[tokio::test]
async fn one_tap_upgrade_asks_when_permissions_grow_and_clears_on_confirm() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![upgradable(PHOTOS)]]);
    answer_json(
        &rig,
        Method::POST,
        upgrade_preview_path(PHOTOS),
        &asking_preview(PHOTOS),
    );
    answer_json(&rig, Method::POST, upgrade_path(PHOTOS), &{});
    connected_with_store(&rig).await;

    // 可更新和角标是核心算的：权限没变的升级在这里直接开始，变的才请主人拿主意。
    let view = rig
        .wait_for(|view| view.updatable.len() == 1 && view.sidebar.updates == 1)
        .await;
    assert_eq!(view.updatable[0].version, "2.0.0");
    let view = rig.wait_for(|view| view.sidebar.apps.len() == 1).await;
    assert!(view.sidebar.apps[0].badge.update);

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeNow {
                plugin_id: PHOTOS.to_owned(),
            },
        })
        .unwrap();
    let view = rig.wait_for(|view| view.confirmation.is_some()).await;
    assert!(view.pending.is_empty(), "{:?}", view.pending);

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradePlugin {
                preview: taking_confirmation(&view, PHOTOS),
                secrets: Default::default(),
                settings: Default::default(),
            },
        })
        .unwrap();
    let state = rig
        .task(PHOTOS, |state| !matches!(state, PluginTaskState::Running))
        .await;
    assert!(matches!(state, PluginTaskState::Succeeded), "{state:?}");
    let view = rig.app.plugins();
    assert!(view.confirmation.is_none() && view.pending.is_empty());
}

#[tokio::test]
async fn dismissing_a_batch_confirmation_keeps_the_unresolved_decision_visible() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![upgradable(PHOTOS)]]);
    answer_json(
        &rig,
        Method::POST,
        upgrade_preview_path(PHOTOS),
        &asking_preview(PHOTOS),
    );
    connected_with_store(&rig).await;
    rig.wait_for(|view| view.updatable.len() == 1).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeAll,
        })
        .unwrap();
    rig.wait_for(|view| {
        view.update_batch
            .as_ref()
            .is_some_and(|batch| batch.finished)
    })
    .await;
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ReviewStoreUpdate {
                plugin_id: PHOTOS.to_owned(),
            },
        })
        .unwrap();
    rig.wait_for(|view| view.confirmation.is_some()).await;
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::DismissStoreConfirmation,
        })
        .unwrap();
    let view = rig.wait_for(|view| view.confirmation.is_none()).await;
    assert!(
        !view.tasks.iter().any(|task| task.id == PHOTOS),
        "没确认就没有任务：{:?}",
        view.tasks
    );
    let batch = view.update_batch.unwrap();
    assert!(batch.finished && batch.needs_attention == 1 && batch.succeeded == 0);
    assert!(matches!(
        batch.items[0].state,
        StoreUpdateState::NeedsDecision
    ));
}
