//! 目标不可用：辅助服务失败不影响目标判断，生命周期迁移中不复用旧的入口路由。

use super::*;

#[tokio::test]
async fn unavailable_target_rejected_independently_of_auxiliary_services() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", false, true);
    let host = home.host("entryapp");
    home.manager.serving_for_test(&entry_id(), &[]);
    let unavailable = home.get(&host, "/", &entry_public()).await;
    assert_eq!(unavailable.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(unavailable.error_kind(), Some("plugin_unavailable"));
    assert!(home.upstream_hits().is_empty());
    home.manager.clients_status_for_test(
        &entry_id(),
        PluginStatus::Degraded {
            reason: "auxiliary service failed".into(),
        },
    );
    home.manager.serving_for_test(&entry_id(), &["app"]);
    let serving = home.get(&host, "/", &entry_public()).await;
    assert_eq!(serving.status, StatusCode::OK);
    home.docker.set_state(
        &app_container(),
        serde_json::json!({
            "Status": "running", "Running": true, "Health": {"Status": "unhealthy"},
        }),
    );
    let unhealthy = home.get(&host, "/", &entry_public()).await;
    assert_eq!(unhealthy.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(unhealthy.error_kind(), Some("plugin_unavailable"));
    assert_eq!(home.upstream_hits().len(), 1);
}

#[tokio::test]
async fn lifecycle_transitions_cannot_reuse_old_clients_route() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", false, true);
    for status in [
        PluginStatus::Installing,
        PluginStatus::Upgrading,
        PluginStatus::Uninstalling,
        PluginStatus::Stopped,
    ] {
        home.manager.clients_status_for_test(&entry_id(), status);
        let reply = home.get(&home.host("entryapp"), "/", &entry_public()).await;
        assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(reply.error_kind(), Some("plugin_unavailable"));
    }
    assert!(home.upstream_hits().is_empty());
    home.manager
        .clients_status_for_test(&entry_id(), PluginStatus::Running);
    let recovered = home.get(&home.host("entryapp"), "/", &entry_public()).await;
    assert_eq!(recovered.status, StatusCode::OK);
}
