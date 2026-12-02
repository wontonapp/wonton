//! 先过网络归属、令牌、声明与确认，再查提供方状态；内部主机名不能冒充能力。

use super::*;

#[tokio::test]
async fn requests_require_an_authenticated_declared_and_approved_connection() {
    let h = Harness::start(None).await;
    register(&h, "torrent_client", "  requires: [torrent_client]");
    rejects(
        &h,
        "torrent_client",
        StatusCode::FORBIDDEN,
        "unauthenticated",
    )
    .await;
    source(&h);
    rejects(
        &h,
        "torrent_client",
        StatusCode::FORBIDDEN,
        "permission_denied",
    )
    .await;

    connect(&h, "torrent_client", Endpoint::Tcp(h.upstream.to_string()));
    h.manager
        .register_for_test(manifest("app.consumer", ""), PluginStatus::Running, None);
    rejects(
        &h,
        "torrent_client",
        StatusCode::FORBIDDEN,
        "permission_denied",
    )
    .await;
    assert_eq!(h.hits.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[tokio::test]
async fn approved_requests_report_a_stopped_or_unhealthy_provider() {
    let h = Harness::start(None).await;
    register(&h, "torrent_client", "  wants: [torrent_client]");
    source(&h);
    connect(&h, "torrent_client", Endpoint::Tcp(h.upstream.to_string()));
    h.manager.serving_for_test(&provider(), &[]);
    rejects(
        &h,
        "torrent_client",
        StatusCode::SERVICE_UNAVAILABLE,
        "dependency_stopped",
    )
    .await;
    h.manager.register_for_test(
        manifest(
            "app.provider",
            "  provides:\n    torrent_client: {service: api, port: 8080}",
        ),
        PluginStatus::Stopped,
        None,
    );
    h.manager.serving_for_test(&provider(), &["api"]);
    rejects(
        &h,
        "torrent_client",
        StatusCode::SERVICE_UNAVAILABLE,
        "dependency_stopped",
    )
    .await;
    assert_eq!(h.hits.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[tokio::test]
async fn arbitrary_internal_hosts_never_become_capability_routes() {
    let h = Harness::start(None).await;
    source(&h);
    for capability in ["unknown", "x-acme.invalid_name", "egress_proxy"] {
        rejects(&h, capability, StatusCode::NOT_FOUND, "unknown_host").await;
    }
}
