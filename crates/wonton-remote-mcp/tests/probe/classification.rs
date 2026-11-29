//! 非 MCP 响应分类：HTML、旧版 SSE、404、503。

use axum::http::{Method, StatusCode};

use super::probe_support::{Options, Server, simple};

#[tokio::test]
async fn probe_html_not_mcp() {
    let remote = Server::remote(Options {
        html: true,
        ..Options::default()
    })
    .await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "not_mcp");
    assert!(!result.to_string().contains("private-body-secret"));
    assert_eq!(remote.requests().len(), 1);
}

#[tokio::test]
async fn probe_405_then_endpoint_event_is_legacy_sse() {
    let remote = Server::remote(Options {
        status: StatusCode::METHOD_NOT_ALLOWED,
        get_body: ": heartbeat\r\n\r\nevent: endpoint\r\ndata: /messages?sessionId=secret-test-value\r\n\r\n".to_owned(),
        ..Options::default()
    }).await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "legacy_sse");
    assert!(!result.to_string().contains("secret-test-value"));
    let requests = remote.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].method, Method::GET);
    assert_eq!(requests[1].headers["accept"], "text/event-stream");
}

#[tokio::test]
async fn probe_404_then_no_endpoint_not_mcp() {
    let remote = Server::remote(Options {
        status: StatusCode::NOT_FOUND,
        ..Options::default()
    })
    .await;
    assert_eq!(simple(&remote).await["outcome"], "not_mcp");
    assert_eq!(remote.requests().len(), 2);
}

#[tokio::test]
async fn probe_legacy_requires_first_noncomment_event() {
    let remote = Server::remote(Options {
        status: StatusCode::BAD_REQUEST,
        get_body: "data: {}\n\nevent: endpoint\ndata: /messages\n\n".to_owned(),
        ..Options::default()
    })
    .await;
    assert_eq!(simple(&remote).await["outcome"], "not_mcp");
}

#[tokio::test]
async fn probe_503_remote_error() {
    let remote = Server::remote(Options {
        status: StatusCode::SERVICE_UNAVAILABLE,
        ..Options::default()
    })
    .await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "remote_error");
    assert_eq!(result["http_status"], 503);
    assert_eq!(remote.requests().len(), 1);
}
