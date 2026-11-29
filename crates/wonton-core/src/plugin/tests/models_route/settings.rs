//! 模型设置页：没有网关时不退回默认 Bot 的网页，已存的模型状态不看探测。

use super::*;

/// 一个随便什么请求都 200 的本地服务，给网页入口的健康检查用；端口由内核分配，不跟别的服务撞。
async fn ok_server() -> u16 {
    let app = Router::new().route("/", get(|| async { "ok" }));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

/// 一个带网页的 Agent 插件，充当默认 Bot（Hermes 那种：没有模型网关时由它自己的设置页接供应商）。
fn agent_with_web(port: u16) -> PluginPackage {
    let yaml = package(
        "  web:\n    image: nginx\n",
        &format!(
            "  agent: {{protocol: matrix}}\n  webui: {{service: web, port: {port}}}\n  permissions: [matrix.bot]"
        ),
    )
    .replace("kind: app", "kind: agent")
    .replace("id: app.test", "id: app.hermes");
    PluginPackage::parse(&yaml, &langs()).unwrap()
}

#[tokio::test]
async fn model_settings_never_opens_the_default_bot_page_without_a_gateway() {
    let bed = bed_with(None).await;
    let manager = &bed.manager;
    let port = ok_server().await;
    manager
        .install_package(agent_with_web(port), &[Permission::MatrixBot], langs())
        .await
        .unwrap();
    manager.set_default_bot_plugin(Some(PluginId::parse("app.hermes").unwrap()));
    // Agent 的模型在 App 里原生地接（ADR-0129），设置页不退回 Agent 自己的网页。
    let error = manager.model_settings(&langs()).await.unwrap_err();
    assert_eq!(error.kind(), "models_unavailable");
}

#[tokio::test]
async fn model_settings_uses_stored_consumer_state_without_probing() {
    let state = Arc::new(Mutex::new(RouteReply {
        listed: true,
        ..RouteReply::default()
    }));
    let bed = bed_with_route(state.clone()).await;
    let before = state.lock().unwrap().catalogs;
    let settings = bed.manager.model_settings(&langs()).await.unwrap();
    assert!(!settings.has_configured_models);
    assert_eq!(state.lock().unwrap().catalogs, before);

    bed.install_consumer().await;
    let before = state.lock().unwrap().catalogs;
    let settings = bed.manager.model_settings(&langs()).await.unwrap();
    assert!(settings.has_configured_models);
    assert_eq!(state.lock().unwrap().catalogs, before);
}
