//! 整个探测共享一个截止时间：覆盖响应体、SSE 体和会话清理，超时后照旧补发 DELETE。

use std::time::{Duration, Instant};

use axum::http::Method;
use serde_json::json;

use super::common::{PROBE_BUDGET, PROBE_LIMIT};
use super::probe_support::{Options, Server, config, probe};

#[tokio::test]
async fn probe_deadline_covers_response_body() {
    let remote = Server::remote(Options {
        hanging_body: true,
        ..Options::default()
    })
    .await;
    let mut config = config();
    config.probe_timeout = PROBE_BUDGET;
    let started = Instant::now();
    let result = probe(&remote.url, config, "none", json!({})).await;
    assert_eq!(result["outcome"], "unreachable");
    assert!(
        started.elapsed() < PROBE_LIMIT,
        "took {:?}",
        started.elapsed()
    );
    let cleanup = remote.requests().pop().unwrap();
    assert_eq!(cleanup.method, Method::DELETE);
    assert_eq!(cleanup.headers["mcp-session-id"], "probe-session");
}

#[tokio::test]
async fn probe_deadline_is_shared_by_all_handshake_steps() {
    // Each step on its own fits the budget; only their sum does not. A per-step
    // budget would send all three handshake requests, a shared one stops after
    // the initialized notification, before tools/list.
    let remote = Server::remote(Options {
        delay_all: Duration::from_secs(1),
        hanging_tools_body: true,
        ..Options::default()
    })
    .await;
    let mut config = config();
    config.probe_timeout = Duration::from_millis(1_700);
    let result = probe(&remote.url, config, "none", json!({})).await;
    assert_eq!(result["outcome"], "unreachable");
    let methods: Vec<_> = remote
        .requests()
        .iter()
        .map(|request| request.method.clone())
        .collect();
    assert_eq!(methods, [Method::POST, Method::POST, Method::DELETE]);
}

#[tokio::test]
async fn probe_deadline_covers_sse_body() {
    let remote = Server::remote(Options {
        sse: true,
        hanging_body: true,
        ..Options::default()
    })
    .await;
    let mut config = config();
    config.probe_timeout = PROBE_BUDGET;
    let started = Instant::now();
    let result = probe(&remote.url, config, "none", json!({})).await;
    assert_eq!(result["outcome"], "unreachable");
    assert!(
        started.elapsed() < PROBE_LIMIT,
        "took {:?}",
        started.elapsed()
    );
    assert_eq!(remote.requests().last().unwrap().method, Method::DELETE);
}

#[tokio::test]
async fn probe_deadline_covers_session_delete() {
    let remote = Server::remote(Options {
        delay_method: Some("DELETE"),
        ..Options::default()
    })
    .await;
    let mut config = config();
    config.probe_timeout = PROBE_BUDGET;
    let started = Instant::now();
    let result = probe(&remote.url, config, "none", json!({})).await;
    assert_eq!(result["outcome"], "unreachable");
    assert_eq!(remote.requests().last().unwrap().method, Method::DELETE);
    assert!(
        started.elapsed() < PROBE_LIMIT,
        "took {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn probe_deadline_still_deletes_negotiated_session() {
    let cases = [
        Options {
            delay_method: Some("notifications/initialized"),
            ..Options::default()
        },
        Options {
            delay_method: Some("tools/list"),
            ..Options::default()
        },
        Options {
            hanging_tools_body: true,
            ..Options::default()
        },
        Options {
            hanging_tools_body: true,
            sse: true,
            ..Options::default()
        },
    ];
    for options in cases {
        let remote = Server::remote(options).await;
        let mut config = config();
        config.probe_timeout = PROBE_BUDGET;
        let result = probe(&remote.url, config, "none", json!({})).await;
        assert_eq!(result["outcome"], "unreachable");
        assert!(result.get("tools").is_none());
        let requests = remote.requests();
        let cleanup = requests.last().unwrap();
        assert_eq!(cleanup.method, Method::DELETE);
        assert_eq!(cleanup.headers["mcp-session-id"], "probe-session");
        assert_eq!(cleanup.headers["mcp-protocol-version"], "2025-06-18");
        assert_eq!(
            requests
                .iter()
                .filter(|request| request.method == Method::DELETE)
                .count(),
            1
        );
    }
}
