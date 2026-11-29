//! 一键安装：不用确认直接开始；任务在跑时再点不起第二条。

use super::*;

#[tokio::test]
async fn one_tap_install_starts_without_a_confirmation_page() {
    let rig = Rig::new().await;
    connected_with_store(&rig).await;

    let view = rig.app.plugins();
    assert!(view.updatable.is_empty() && view.sidebar.updates == 0);
    assert!(view.confirmation.is_none() && view.pending.is_empty());

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::InstallNow {
                source: "github:owner/app.photos".to_owned(),
            },
        })
        .unwrap();
    let state = rig
        .task(PHOTOS, |state| !matches!(state, PluginTaskState::Running))
        .await;
    assert!(
        matches!(state, PluginTaskState::Succeeded),
        "一键获取应该直接开始并做完：{state:?}"
    );
    let view = rig.app.plugins();
    assert!(view.confirmation.is_none() && view.pending.is_empty());
}

#[tokio::test]
async fn one_tap_on_a_running_task_is_ignored() {
    let rig = Rig::new().await;
    connected_with_store(&rig).await;
    rig.core.hold(Method::POST, "/_wonton/api/plugins");
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::InstallNow {
                source: "github:owner/app.photos".to_owned(),
            },
        })
        .unwrap();
    rig.wait_for(|view| {
        view.tasks
            .iter()
            .any(|task| task.id == PHOTOS && task.state == PluginTaskState::Running)
    })
    .await;

    // 任务在跑：再点一次不起第二条。
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::InstallNow {
                source: "github:owner/app.photos".to_owned(),
            },
        })
        .unwrap();
    rig.core.release(Method::POST, "/_wonton/api/plugins");
    let state = rig
        .task(PHOTOS, |state| !matches!(state, PluginTaskState::Running))
        .await;
    assert!(matches!(state, PluginTaskState::Succeeded), "{state:?}");
    let view = rig.app.plugins();
    assert!(
        view.pending.is_empty() && view.tasks.iter().filter(|task| task.id == PHOTOS).count() == 1,
        "同一个插件只有一条任务：{:?}",
        view.tasks
    );
}
