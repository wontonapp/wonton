//! 成功握手：JSON 与 SSE 两种初始化、405 的 DELETE、无 tools 能力和无会话远端。

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::probe_support::{Options, Server, initialize, simple};

async fn successful_handshake(sse: bool, delete_status: StatusCode) {
    let remote = Server::remote(Options {
        sse,
        delete_status,
        ..Options::default()
    })
    .await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "ok", "{result}");
    assert_eq!(result["http_status"], 200);
    assert_eq!(result["tools"], json!(["search"]));
    let requests = remote.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[0].body["method"], "initialize");
    assert_eq!(requests[0].body["params"]["protocolVersion"], "2025-11-25");
    assert_eq!(
        requests[0].headers["accept"],
        "application/json, text/event-stream"
    );
    assert!(!requests[0].headers.contains_key("mcp-session-id"));
    assert_eq!(requests[1].body["method"], "notifications/initialized");
    assert!(requests[1].body.get("id").is_none());
    assert_eq!(requests[2].body["method"], "tools/list");
    assert_eq!(requests[3].method, Method::DELETE);
    for request in &requests[1..] {
        assert_eq!(request.headers["mcp-session-id"], "probe-session");
        assert_eq!(request.headers["mcp-protocol-version"], "2025-06-18");
        assert!(
            !request
                .headers
                .keys()
                .any(|name| name.as_str().starts_with("x-wonton-"))
        );
    }
}

#[tokio::test]
async fn probe_ok_json() {
    successful_handshake(false, StatusCode::NO_CONTENT).await;
}

#[tokio::test]
async fn probe_ok_sse() {
    successful_handshake(true, StatusCode::NO_CONTENT).await;
}

#[tokio::test]
async fn probe_delete_405_is_accepted() {
    successful_handshake(false, StatusCode::METHOD_NOT_ALLOWED).await;
}

#[tokio::test]
async fn probe_without_tools_capability_skips_tools_list() {
    let mut value = initialize();
    value["result"]["capabilities"] = json!({});
    let remote = Server::remote(Options {
        initialize: value,
        ..Options::default()
    })
    .await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "ok");
    assert!(result.get("tools").is_none());
    let requests = remote.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[1].body["method"], "notifications/initialized");
    assert_eq!(requests[2].method, Method::DELETE);
}

#[tokio::test]
async fn probe_stateless_remote_does_not_delete_unnegotiated_session() {
    let remote = Server::remote(Options {
        session: false,
        ..Options::default()
    })
    .await;
    assert_eq!(simple(&remote).await["outcome"], "ok");
    let requests = remote.requests();
    assert_eq!(requests.len(), 3);
    assert!(
        !requests
            .iter()
            .any(|request| request.method == Method::DELETE)
    );
    assert!(
        requests
            .iter()
            .all(|request| !request.headers.contains_key("mcp-session-id"))
    );
}
