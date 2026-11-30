//! 直连固定：Host 头和 TLS SNI 原样保留，不跟随重定向。

use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Redirect;
use axum::routing::get;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use wonton_remote_mcp::{AddressPolicy, Config};

use super::network_support::{Answers, client, connector, forward, serve};

#[tokio::test]
async fn direct_pin_preserves_host_header() {
    let remote = serve(Router::new().route(
        "/mcp",
        get(|headers: HeaderMap| async move { headers["host"].to_str().unwrap().to_owned() }),
    ))
    .await;
    let resolver = Answers::fixed("127.0.0.1");
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: resolver.clone(),
        ..Config::default()
    })
    .await;
    let target = format!("http://unresolvable.invalid:{}/mcp", remote.address.port());
    let response = forward(&client(), service.address, &target).await;
    assert_eq!(
        response.text().await.unwrap(),
        format!("unresolvable.invalid:{}", remote.address.port())
    );
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 1);
    assert_eq!(*resolver.hosts.lock().unwrap(), ["unresolvable.invalid"]);
    assert_eq!(remote.connections.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn direct_pin_retains_tls_sni() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (observed, sni) = oneshot::channel();
    let tls = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let hello =
            tokio_rustls::LazyConfigAcceptor::new(rustls::server::Acceptor::default(), socket)
                .await
                .unwrap();
        observed
            .send(hello.client_hello().server_name().unwrap().to_owned())
            .unwrap();
    });
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: Answers::fixed("127.0.0.1"),
        ..Config::default()
    })
    .await;
    let response = forward(
        &client(),
        service.address,
        &format!("https://tls.example:{port}/mcp"),
    )
    .await;
    let result: Value = response.json().await.unwrap();
    assert_eq!(result["outcome"], "unreachable");
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(1), sni)
            .await
            .unwrap()
            .unwrap(),
        "tls.example"
    );
    tls.await.unwrap();
}

#[tokio::test]
async fn redirects_are_not_followed() {
    let destination = serve(Router::new().route("/mcp", get(|| async { "do not follow" }))).await;
    let location = format!("http://127.0.0.1:{}/mcp", destination.address.port());
    let remote = serve(Router::new().route(
        "/mcp",
        get(move || async move { Redirect::temporary(&location) }),
    ))
    .await;
    let resolver = Answers::fixed("127.0.0.1");
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: resolver.clone(),
        ..Config::default()
    })
    .await;
    let target = format!("http://remote.example:{}/mcp", remote.address.port());
    let response = forward(&client(), service.address, &target).await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert!(!response.headers().contains_key("location"));
    assert_eq!(
        response.json::<Value>().await.unwrap()["outcome"],
        "remote_error"
    );
    assert_eq!(destination.connections.load(Ordering::SeqCst), 0);
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 1);
}
