//! 取预览失败：留一条失败的任务，关掉后按钮回到“获取”。

use super::*;

#[tokio::test]
async fn a_failed_preview_leaves_a_failed_task_instead_of_a_page() {
    let rig = Rig::new().await;
    connected_with_store(&rig).await;
    rig.core.answer(
        Method::POST,
        "/_wonton/api/plugins/preview",
        core_error(503, "source_unavailable", "连不上来源"),
    );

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
    let PluginTaskState::Failed { reason, message } = state else {
        panic!("取不到预览要留一条失败的任务：{state:?}")
    };
    assert_eq!(reason, PluginFailure::SourceUnavailable);
    assert_eq!(message, "连不上来源");
    let view = rig.app.plugins();
    assert!(view.pending.is_empty() && view.confirmation.is_none());

    // 关掉这条失败的任务，按钮就回到“获取”。
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::DismissPluginTask {
                id: PHOTOS.to_owned(),
            },
        })
        .unwrap();
    let view = rig.wait_for(|view| view.tasks.is_empty()).await;
    assert!(view.tasks.is_empty());
}
