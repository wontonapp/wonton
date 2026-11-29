//! 远端 URL 与转发头的预处理：保留头提前拒绝、去掉 endpoint 查询串、未展开的密钥。

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::probe_support::{Options, Server, config, probe};

#[tokio::test]
async fn probe_rejects_reserved_headers_before_contacting_remote() {
    let remote = Server::remote(Options::default()).await;
    for header in [
        "Host",
        "X-Wonton-Plugin",
        "Connection",
        "Content-Length",
        "Mcp-Session-Id",
        "MCP-Protocol-Version",
    ] {
        let mut headers = serde_json::Map::new();
        headers.insert(header.to_owned(), json!("private-header-value"));
        let result = probe(&remote.url, config(), "header", Value::Object(headers)).await;
        assert_eq!(result["outcome"], "invalid", "{header}: {result}");
        assert!(!result.to_string().contains("private-header-value"));
    }
    assert!(remote.requests().is_empty());
}

#[tokio::test]
async fn probe_wellknown_drops_endpoint_query() {
    let remote = Server::remote(Options {
        status: StatusCode::UNAUTHORIZED,
        ..Options::default()
    })
    .await;
    let url = format!("{}?token=private-url-secret", remote.url);
    let result = probe(&url, config(), "none", json!({})).await;
    assert_eq!(result["outcome"], "needs_header_secret");
    assert!(!result.to_string().contains("private-url-secret"));
    let requests = remote.requests();
    assert_eq!(requests.len(), 3);
    assert!(
        requests[1..]
            .iter()
            .all(|request| request.uri.query().is_none())
    );
}

#[tokio::test]
async fn probe_rejects_unexpanded_url_secret() {
    let remote = Server::remote(Options::default()).await;
    let result = probe(
        &format!("{}?key={{secret:api_key}}", remote.url),
        config(),
        "none",
        json!({}),
    )
    .await;
    assert_eq!(result["outcome"], "invalid");
    assert!(remote.requests().is_empty());
}
