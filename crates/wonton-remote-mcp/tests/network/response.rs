//! 响应处理：响应头有截止时间但不限制 SSE 正文，压缩字节原样透传。

use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::StatusCode;
use axum::routing::get;
use futures_util::stream;
use serde_json::Value;
use wonton_remote_mcp::{AddressPolicy, Config};

use super::network_support::{Answers, client, connector, forward, serve};

#[tokio::test]
async fn response_headers_deadline_does_not_limit_sse_body() {
    let remote = serve(Router::new().route(
        "/mcp",
        get(|| async {
            let body = Body::from_stream(stream::once(async {
                tokio::time::sleep(Duration::from_millis(250)).await;
                Ok::<_, std::io::Error>("data: eventual event\n\n")
            }));
            ([("content-type", "text/event-stream")], body)
        }),
    ))
    .await;
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: Answers::fixed("127.0.0.1"),
        connect_timeout: Duration::from_millis(100),
        ..Config::default()
    })
    .await;
    let target = format!("http://remote.example:{}/mcp", remote.address.port());
    let response = forward(&client(), service.address, &target).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.text().await.unwrap(), "data: eventual event\n\n");
}

#[tokio::test]
async fn response_headers_have_a_deadline() {
    let remote = serve(Router::new().route(
        "/mcp",
        get(|| async {
            tokio::time::sleep(Duration::from_secs(2)).await;
            "too late"
        }),
    ))
    .await;
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: Answers::fixed("127.0.0.1"),
        connect_timeout: Duration::from_millis(50),
        ..Config::default()
    })
    .await;
    let target = format!("http://remote.example:{}/mcp", remote.address.port());
    let response = tokio::time::timeout(
        Duration::from_secs(1),
        forward(&client(), service.address, &target),
    )
    .await
    .unwrap();
    let result: Value = response.json().await.unwrap();
    assert_eq!(result["outcome"], "unreachable");
}

#[tokio::test]
async fn compressed_response_bytes_are_not_modified() {
    const GZIP: &[u8] = &[
        31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 203, 72, 205, 201, 201, 7, 0, 134, 166, 16, 54, 5, 0, 0, 0,
    ];
    let remote = serve(Router::new().route(
        "/mcp",
        get(|| async { ([("content-encoding", "gzip")], GZIP) }),
    ))
    .await;
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: Answers::fixed("127.0.0.1"),
        ..Config::default()
    })
    .await;
    let target = format!("http://remote.example:{}/mcp", remote.address.port());
    let response = forward(&client(), service.address, &target).await;
    assert_eq!(response.headers()["content-encoding"], "gzip");
    assert_eq!(response.bytes().await.unwrap().as_ref(), GZIP);
}
