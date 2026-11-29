//! 安装预览：申请 models 的使用方在缺默认模型时提示先接模型；不申请的 Agent 和应用不受提示。

use super::*;

#[tokio::test]
async fn agent_without_models_permission_is_left_alone() {
    let state = Arc::new(Mutex::new(RouteReply::default()));
    let bed = bed_with_route(state.clone()).await;
    let source = package(
        "  agent:\n    image: agent\n",
        "  agent: {protocol: matrix}\n  permissions: [matrix.bot]",
    )
    .replace("kind: app", "kind: agent");
    // 默认路由缺模型时，没申请 models 的 Agent 的安装预览也不提“先接模型”：它用自己的模型接入。
    let parsed = PluginPackage::parse(&source, &langs()).unwrap();
    let preview = bed
        .manager
        .preview_install(&parsed, &langs())
        .await
        .unwrap();
    assert!(
        !preview
            .notices
            .iter()
            .any(|n| n.text.contains("Connect a model provider")),
        "{:?}",
        preview.notices
    );
    bed.manager
        .install(&source, &[Permission::MatrixBot], langs())
        .await
        .unwrap();
    let id = PluginId::parse("app.test").unwrap();
    assert!(matches!(
        bed.manager.status_of(&id),
        Some(PluginStatus::Running)
    ));
    bed.manager.watch_containers().await;
    // 不经网关的 Agent 不受网关影响：不探测、没有提示、状态照常。
    assert_eq!(state.lock().unwrap().completions, 0);
    let detail = bed
        .manager
        .judged_detail(&id, &super::super::github::zh())
        .await
        .unwrap();
    assert!(detail.hints.is_empty());
    assert!(matches!(
        bed.manager.status_of(&id),
        Some(PluginStatus::Running)
    ));
}

#[tokio::test]
async fn preview_warns_when_default_model_is_missing_and_goes_quiet_when_listed() {
    let state = Arc::new(Mutex::new(RouteReply::default()));
    let bed = bed_with_route(state.clone()).await;
    let parsed = PluginPackage::parse(&consumer(), &langs()).unwrap();
    let preview = bed
        .manager
        .preview_install(&parsed, &langs())
        .await
        .unwrap();
    assert!(preview.blocked.is_none());
    assert!(
        preview
            .notices
            .iter()
            .any(|n| n.emphasis && n.text.contains("Connect a model provider")),
        "{:?}",
        preview.notices
    );

    // 模型接上：预览安静下来。
    state.lock().unwrap().listed = true;
    let preview = bed
        .manager
        .preview_install(&parsed, &langs())
        .await
        .unwrap();
    assert!(
        !preview
            .notices
            .iter()
            .any(|n| n.text.contains("Connect a model provider")),
        "{:?}",
        preview.notices
    );

    // 不申请 models 的普通应用：不提示。
    state.lock().unwrap().listed = false;
    let plain = PluginPackage::parse(
        &package("  web:\n    image: nginx\n", "  permissions: []"),
        &langs(),
    )
    .unwrap();
    let preview = bed.manager.preview_install(&plain, &langs()).await.unwrap();
    assert!(
        !preview
            .notices
            .iter()
            .any(|n| n.text.contains("Connect a model provider")),
        "{:?}",
        preview.notices
    );
}
