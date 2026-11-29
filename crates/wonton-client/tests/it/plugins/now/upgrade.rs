//! 单个插件升级：权限和接应用都不用时直接开始；阶段照实显示。

use super::*;

/// 升级预览里有想用它的应用、核心也收勾选：一键升级停下让主人决定，勾上的进请求（ADR-0053 第 3 条）。
#[tokio::test]
async fn one_tap_upgrade_asks_for_wanting_apps_and_sends_the_checks() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![upgradable(PHOTOS)]]);
    let mut wanted = asking_preview(PHOTOS);
    wanted.permissions[0].added = false;
    wanted.upgrade_from = Some("1.0.0".to_owned());
    wanted.upgrade_connects = true;
    wanted.wanting_plugins = vec![CapabilityProviderRef {
        id: "app.music".to_owned(),
        title: "音乐".to_owned(),
        high_privilege: true,
    }];
    answer_json(&rig, Method::POST, upgrade_preview_path(PHOTOS), &wanted);
    answer_json(&rig, Method::POST, upgrade_path(PHOTOS), &{});
    connected_with_store(&rig).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeNow {
                plugin_id: PHOTOS.to_owned(),
            },
        })
        .unwrap();
    let view = rig.wait_for(|view| view.confirmation.is_some()).await;
    let mut taken = taking_confirmation(&view, PHOTOS);
    assert_eq!(taken.wanting_plugins.len(), 1);
    assert!(taken.connected_plugins.is_empty(), "默认一个都不接");
    taken.connected_plugins.push("app.music".to_owned());
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradePlugin {
                preview: taken,
                secrets: Default::default(),
                settings: Default::default(),
            },
        })
        .unwrap();
    let state = rig
        .task(PHOTOS, |state| !matches!(state, PluginTaskState::Running))
        .await;
    assert!(matches!(state, PluginTaskState::Succeeded), "{state:?}");
    let sent: serde_json::Value =
        serde_json::from_str(&rig.core.seen(&Method::POST, &upgrade_path(PHOTOS))[0].body).unwrap();
    assert_eq!(sent["connect_plugins"], serde_json::json!(["app.music"]));
}

/// 旧核不带 `upgrade_connects`：预览里虽然列了想用它的应用，也没有开关，静默升级就行。
#[tokio::test]
async fn one_tap_upgrade_skips_the_page_when_the_core_cannot_connect() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![upgradable(PHOTOS)]]);
    let mut wanted = asking_preview(PHOTOS);
    wanted.permissions[0].added = false;
    wanted.upgrade_from = Some("1.0.0".to_owned());
    wanted.wanting_plugins = vec![CapabilityProviderRef {
        id: "app.music".to_owned(),
        title: "音乐".to_owned(),
        high_privilege: true,
    }];
    answer_json(&rig, Method::POST, upgrade_preview_path(PHOTOS), &wanted);
    answer_json(&rig, Method::POST, upgrade_path(PHOTOS), &{});
    connected_with_store(&rig).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeNow {
                plugin_id: PHOTOS.to_owned(),
            },
        })
        .unwrap();
    let state = rig
        .task(PHOTOS, |state| !matches!(state, PluginTaskState::Running))
        .await;
    assert!(matches!(state, PluginTaskState::Succeeded), "{state:?}");
    assert!(rig.app.plugins().confirmation.is_none());
    let sent: serde_json::Value =
        serde_json::from_str(&rig.core.seen(&Method::POST, &upgrade_path(PHOTOS))[0].body).unwrap();
    assert_eq!(sent["connect_plugins"], serde_json::json!([]));
}

/// 家里的服务器在做的升级：任务里看得到它报到的阶段，做完清掉。
#[tokio::test]
async fn upgrade_task_shows_the_stages_the_server_reports() {
    let rig = Rig::new().await;
    let upgrading = |stage: InstallStage, percent: Option<u8>| {
        let mut plugin = installed(PHOTOS, PluginState::Upgrading);
        plugin.install_progress = Some(InstallProgress { stage, percent });
        plugin
    };
    rig.core.set_lists(vec![
        vec![upgradable(PHOTOS)],
        vec![upgrading(InstallStage::PullingImages, Some(40))],
        vec![upgrading(InstallStage::WaitingForBot, None)],
        vec![running(PHOTOS)],
    ]);
    answer_json(
        &rig,
        Method::POST,
        upgrade_preview_path(PHOTOS),
        &preview(PHOTOS),
    );
    answer_json(&rig, Method::POST, upgrade_path(PHOTOS), &{});
    // 升级请求按住不回：家里的服务器还在拉镜像、重建。
    rig.core.hold(Method::POST, &upgrade_path(PHOTOS));
    connected_with_store(&rig).await;
    rig.wait_for(|view| view.updatable.len() == 1).await;

    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::UpgradeNow {
                plugin_id: PHOTOS.to_owned(),
            },
        })
        .unwrap();
    rig.wait_for(|view| {
        view.tasks.iter().any(|task| {
            task.id == PHOTOS
                && task.install_progress.as_ref().is_some_and(|progress| {
                    progress.stage == InstallStage::PullingImages && progress.percent == Some(40)
                })
        })
    })
    .await;
    // 阶段推进到等 Bot 上线，百分比没有了也照实说。
    rig.wait_for(|view| {
        view.tasks.iter().any(|task| {
            task.install_progress
                .as_ref()
                .is_some_and(|progress| progress.stage == InstallStage::WaitingForBot)
        })
    })
    .await;

    // 放行升级请求：做完，阶段清掉。
    rig.core.release(Method::POST, &upgrade_path(PHOTOS));
    let state = rig
        .task(PHOTOS, |state| !matches!(state, PluginTaskState::Running))
        .await;
    assert!(matches!(state, PluginTaskState::Succeeded), "{state:?}");
    let view = rig.app.plugins();
    let task = view.tasks.iter().find(|task| task.id == PHOTOS).unwrap();
    assert!(
        task.install_progress.is_none(),
        "做完了不该还挂着阶段：{:?}",
        task.install_progress
    );
}
