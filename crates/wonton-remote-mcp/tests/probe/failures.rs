//! 握手失败：形态错误的 initialize、后续步骤失败和非法 JSON/SSE，都要报错并清理会话。

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::probe_support::{Options, Server, initialize, simple};

#[tokio::test]
async fn probe_malformed_initialize_is_never_ok() {
    let valid = initialize();
    let mut wrong_id = valid.clone();
    wrong_id["id"] = json!(77);
    let mut wrong_jsonrpc = valid.clone();
    wrong_jsonrpc["jsonrpc"] = json!("1.0");
    let mut unsupported = valid.clone();
    unsupported["result"]["protocolVersion"] = json!("2099-01-01");
    let malformed = [
        json!({}),
        json!({"jsonrpc":"2.0","id":1,"result":{}}),
        json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-11-25","capabilities":{}}}),
        json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-11-25","serverInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","id":1,"error":{"code":-32603,"message":"private-body-secret"}}),
        wrong_id,
        wrong_jsonrpc,
        unsupported,
    ];
    for sse in [false, true] {
        for initialize in malformed.clone() {
            let remote = Server::remote(Options {
                initialize,
                sse,
                ..Options::default()
            })
            .await;
            let result = simple(&remote).await;
            assert_eq!(result["outcome"], "remote_error", "{result}");
            assert!(!result.to_string().contains("private-body-secret"));
            let requests = remote.requests();
            assert_eq!(requests.len(), 2);
            assert_eq!(requests[1].method, Method::DELETE);
            assert_eq!(requests[1].headers["mcp-session-id"], "probe-session");
        }
    }
}

#[tokio::test]
async fn probe_later_handshake_failures_are_reported_and_cleaned_up() {
    let cases = [
        Options {
            notification_status: StatusCode::BAD_REQUEST,
            ..Options::default()
        },
        Options {
            tools_status: StatusCode::SERVICE_UNAVAILABLE,
            ..Options::default()
        },
        Options {
            tools: json!({"jsonrpc":"2.0","id":2,"result":{}}),
            ..Options::default()
        },
        Options {
            delete_status: StatusCode::SERVICE_UNAVAILABLE,
            ..Options::default()
        },
    ];
    for options in cases {
        let remote = Server::remote(options).await;
        let result = simple(&remote).await;
        assert_eq!(result["outcome"], "remote_error", "{result}");
        assert!(result.get("tools").is_none());
        let requests = remote.requests();
        let cleanup = requests.last().unwrap();
        assert_eq!(cleanup.method, Method::DELETE);
        assert_eq!(cleanup.headers["mcp-session-id"], "probe-session");
        assert_eq!(cleanup.headers["mcp-protocol-version"], "2025-06-18");
    }
}

#[tokio::test]
async fn probe_invalid_json_or_sse_initialize_is_remote_error() {
    for (sse, raw) in [
        (false, "{invalid-json"),
        (true, "event: message\ndata: {invalid-json\n\n"),
    ] {
        let remote = Server::remote(Options {
            sse,
            raw_initialize: Some(raw),
            ..Options::default()
        })
        .await;
        let result = simple(&remote).await;
        assert_eq!(result["outcome"], "remote_error");
        assert!(result.get("tools").is_none());
        assert_eq!(remote.requests().last().unwrap().method, Method::DELETE);
    }
}
