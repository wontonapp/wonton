//! 全部升级：需要决定的留在批次行内，结果的中间失败保留，关掉不打断其他任务。

use super::*;

#[tokio::test]
async fn upgrade_all_leaves_decisions_inline_without_covering_progress() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![
        upgradable("app.plain"),
        upgradable("app.risky"),
        upgradable("app.risky2"),
    ]]);
    answer_json(
        &rig,
        Method::POST,
        upgrade_preview_path("app.plain"),
        &preview("app.plain"),
    );
    answer_json(&rig, Method::POST, upgrade_path("app.plain"), &{});
    for id in ["app.risky", "app.risky2"] {
        answer_json(
            &rig,
            Method::POST,
            upgrade_preview_path(id),
            &asking_preview(id),
        );
        answer_json(&rig, Method::POST, upgrade_path(id), &{});
    }
    connected_with_store(&rig).await;
    rig.wait_for(|view| view.updatable.len() == 3).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeAll,
        })
        .unwrap();
    // 不用决定的直接更新；需要决定的留在批次行内，不能自动盖住进展。
    let state = rig
        .task("app.plain", |state| {
            !matches!(state, PluginTaskState::Running)
        })
        .await;
    assert!(matches!(state, PluginTaskState::Succeeded), "{state:?}");
    let view = rig
        .wait_for(|view| {
            view.update_batch.as_ref().is_some_and(|batch| {
                batch.finished && batch.succeeded == 1 && batch.needs_attention == 2
            })
        })
        .await;
    assert!(view.confirmation.is_none());
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ReviewStoreUpdate {
                plugin_id: "app.risky".to_owned(),
            },
        })
        .unwrap();
    let view = rig.wait_for(|view| view.confirmation.is_some()).await;
    taking_confirmation(&view, "app.risky");

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradePlugin {
                preview: taking_confirmation(&view, "app.risky"),
                secrets: Default::default(),
                settings: Default::default(),
            },
        })
        .unwrap();
    rig.wait_for(|view| view.confirmation.is_none()).await;
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ReviewStoreUpdate {
                plugin_id: "app.risky2".to_owned(),
            },
        })
        .unwrap();
    let view = rig.wait_for(|view| view.confirmation.is_some()).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradePlugin {
                preview: taking_confirmation(&view, "app.risky2"),
                secrets: Default::default(),
                settings: Default::default(),
            },
        })
        .unwrap();
    let view = rig
        .wait_for(|view| {
            view.update_batch.as_ref().is_some_and(|batch| {
                batch.finished
                    && batch.succeeded == 3
                    && batch.failed == 0
                    && batch.needs_attention == 0
            })
        })
        .await;
    assert!(view.confirmation.is_none() && view.pending.is_empty());
}

#[tokio::test]
async fn bulk_results_retain_middle_failure_and_clear_without_canceling_other_work() {
    let rig = Rig::new().await;
    let ids = ["app.first", "app.middle", "app.last"];
    rig.core
        .set_lists(vec![ids.iter().map(|id| upgradable(id)).collect()]);
    for id in ids {
        let mut latest = preview(id);
        latest.version = "3.0.0".to_owned();
        answer_json(&rig, Method::POST, upgrade_preview_path(id), &latest);
        if id != ids[1] {
            answer_json(&rig, Method::POST, upgrade_path(id), &{});
        }
    }
    rig.core.hold(Method::POST, &upgrade_preview_path(ids[0]));
    rig.core.hold(Method::POST, &upgrade_path(ids[2]));
    rig.core.answer(
        Method::POST,
        &upgrade_path(ids[1]),
        core_error(503, "source_unavailable", "source offline"),
    );
    connected_with_store(&rig).await;
    rig.wait_for(|view| view.updatable.len() == 3).await;
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeAll,
        })
        .unwrap();
    let view = rig
        .wait_for(|view| {
            view.update_batch
                .as_ref()
                .is_some_and(|batch| matches!(batch.items[0].state, StoreUpdateState::Checking))
        })
        .await;
    let batch = view.update_batch.unwrap();
    assert!(!batch.finished);
    assert_eq!(
        batch
            .items
            .iter()
            .map(|item| item.app.plugin_id.as_str())
            .collect::<Vec<_>>(),
        ids
    );
    assert!(matches!(batch.items[1].state, StoreUpdateState::Queued));
    assert!(matches!(batch.items[2].state, StoreUpdateState::Queued));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::DismissStoreUpdates,
        })
        .unwrap();
    assert!(rig.app.plugins().update_batch.is_some());
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeAll,
        })
        .unwrap();
    rig.core
        .release(Method::POST, &upgrade_preview_path(ids[0]));
    let view = rig
        .wait_for(|view| {
            view.update_batch
                .as_ref()
                .is_some_and(|batch| batch.failed == 1 && !batch.finished)
        })
        .await;
    assert!(view.confirmation.is_none());
    rig.core.release(Method::POST, &upgrade_path(ids[2]));
    let view = rig
        .wait_for(|view| {
            view.update_batch
                .as_ref()
                .is_some_and(|batch| batch.finished)
        })
        .await;
    let batch = view.update_batch.unwrap();
    assert_eq!(
        (batch.succeeded, batch.failed, batch.needs_attention),
        (2, 1, 0)
    );
    assert!(batch.items.iter().all(|item| item.app.version == "3.0.0"));
    assert!(
        matches!(&batch.items[1].state, StoreUpdateState::Task { task }
        if matches!(&task.state, PluginTaskState::Failed { reason: PluginFailure::SourceUnavailable, message }
            if message == "source offline"))
    );
    assert_single_bulk_requests(&rig, &ids);
    start_unrelated_install(&rig).await;
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::DismissStoreUpdates,
        })
        .unwrap();
    let view = rig.app.plugins();
    assert!(view.update_batch.is_none());
    assert_eq!(view.tasks.len(), 1);
    assert_eq!(view.tasks[0].id, PHOTOS);
    assert!(view.tasks[0].state.in_progress());
    rig.core.release(Method::POST, "/_wonton/api/plugins");
}

async fn start_unrelated_install(rig: &Rig) {
    rig.core.hold(Method::POST, "/_wonton/api/plugins");
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::InstallNow {
                source: "github:owner/app.photos".to_owned(),
            },
        })
        .unwrap();
    rig.task(PHOTOS, |state| matches!(state, PluginTaskState::Running))
        .await;
}

fn assert_single_bulk_requests(rig: &Rig, ids: &[&str]) {
    for id in ids {
        assert_eq!(
            rig.core
                .seen(&Method::POST, &upgrade_preview_path(id))
                .len(),
            1
        );
        assert_eq!(rig.core.seen(&Method::POST, &upgrade_path(id)).len(), 1);
    }
}
