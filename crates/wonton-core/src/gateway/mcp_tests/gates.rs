//! 总线入口的鉴权、错误映射和文字语言。

use http_body_util::BodyExt;
use hyper::StatusCode;
use hyper::header::{self, HeaderValue};
use serde_json::Value;

use super::permissions::post_from_plugin_network;
use super::{ERROR_HEADER, Home, start};
use crate::plugin::Permission;

/// Agent 权限确认的入口和 MCP 总线同一道门（ADR-0035）。
#[tokio::test]
async fn the_agent_permission_entry_is_behind_the_same_gate() {
    let path = wonton_protocol::AGENT_PERMISSION_PATH;
    let response = post_from_plugin_network(&start(None).await, path).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let without = start(Some(vec![Permission::Models])).await;
    let response = post_from_plugin_network(&without, path).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let with = start(Some(vec![Permission::Tools])).await;
    let response = post_from_plugin_network(&with, path).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        response.headers()[ERROR_HEADER],
        HeaderValue::from_static("invalid_input")
    );
}

#[tokio::test]
async fn only_plugin_networks_with_the_tools_permission_get_in() {
    async fn probe(home: &Home) -> hyper::Response<hyper::body::Incoming> {
        post_from_plugin_network(home, "/mcp").await
    }
    let without = start(Some(vec![Permission::Models])).await;
    let response = probe(&without).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        response.headers()[ERROR_HEADER],
        HeaderValue::from_static("permission_denied")
    );
    let outsider = start(None).await;
    let response = probe(&outsider).await;
    assert_eq!(
        response.headers()[ERROR_HEADER],
        HeaderValue::from_static("unauthenticated")
    );
}

/// 核心还在恢复、来源还没登记：和网关的 Bot 门一样答可重试的 503，不答 403。上游按状态码分永久和暂时
/// （`_classify_mcp_failure`），403 会把它打进 auth park，一 park 就是 300 秒一次的自探；同一个来源恢复后再来才答 403。
#[tokio::test]
async fn an_unregistered_source_while_restoring_is_retryable() {
    let home = start(None).await;
    let restoring = home.manager.restoring_guard();
    let response = post_from_plugin_network(&home, "/mcp").await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        response.headers()[header::RETRY_AFTER],
        HeaderValue::from_static("5")
    );
    drop(restoring);
    let response = post_from_plugin_network(&home, "/mcp").await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

/// MCP 总线的文字按主人的语言写（ADR-0043）：Agent 的调用没有请求头，用 owner_languages；
/// 期望值由目录格式化出来比，ja 和 en 要真的不同。
#[tokio::test]
async fn mcp_messages_follow_the_owner_languages() {
    use crate::l10n::CATALOG;

    let home = start(Some(vec![Permission::Models])).await;
    home.gateway
        .plugins
        .note_person_languages("owner", Some("ja"));
    let response = post_from_plugin_network(&home, "/mcp").await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let reply: Value = serde_json::from_slice(&body).unwrap();
    // 权限检查报的是调用方（Agent 的插件）的编号，不是被调用的应用。
    let args = &[("id", "com.example.agent".into())];
    let expected =
        |tag: &str| CATALOG.format(CATALOG.negotiate(&[tag]), "gateway-tools-permission", args);
    assert_eq!(reply["error"]["message"], expected("ja"));
    assert_ne!(expected("ja"), expected("en"));
}
