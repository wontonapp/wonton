//! 严格 URL：只收 https 域名，不带凭据和片段。

use std::sync::atomic::Ordering;

use axum::http::StatusCode;
use wonton_remote_mcp::Config;

use super::network_support::{Answers, client, connector, forward};

#[tokio::test]
async fn strict_urls_require_https_and_domain_without_credentials() {
    let resolver = Answers::fixed("127.0.0.1");
    let service = connector(Config {
        resolver: resolver.clone(),
        ..Config::default()
    })
    .await;
    for target in [
        "http://remote.example/mcp",
        "https://127.0.0.1/mcp",
        "https://[::1]/mcp",
        "https://[::ffff:127.0.0.1]/mcp",
        "https://localhost/mcp",
        "https://remote.localhost/mcp",
        "https://remote.localhost./mcp",
        "https://single-label/mcp",
        "https://username:password@remote.example/mcp",
        "https://remote.example/mcp#secret-fragment",
    ] {
        let response = forward(&client(), service.address, target).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{target}");
    }
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 0);
}
