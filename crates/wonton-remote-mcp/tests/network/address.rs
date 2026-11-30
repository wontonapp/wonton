//! 地址策略：非公网答案一律拦、额外网段和 v4 映射别名、每次连接重新解析，代理预检每个答案。

use std::net::IpAddr;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use serde_json::Value;
use wonton_remote_mcp::{AddressPolicy, Config};

use super::common::NONPUBLIC;
use super::network_support::{Answers, RejectingProxy, client, connector, forward, serve};

#[tokio::test]
async fn blocks_private_resolutions() {
    let remote = serve(Router::new().route("/mcp", get(|| async { "must not connect" }))).await;
    let client = client();
    for address in NONPUBLIC {
        let forbidden: IpAddr = address.parse().unwrap();
        for addresses in [
            vec!["8.8.8.8".parse().unwrap(), forbidden],
            vec![forbidden, "2606:4700:4700::1111".parse().unwrap()],
        ] {
            let resolver = Answers::new(vec![addresses]);
            let service = connector(Config {
                resolver: resolver.clone(),
                connect_timeout: Duration::from_millis(100),
                ..Config::default()
            })
            .await;
            let target = format!("https://remote.example:{}/mcp", remote.address.port());
            let response = forward(&client, service.address, &target).await;
            let result: Value = response.json().await.unwrap();
            assert_eq!(result["outcome"], "blocked_address", "{address}");
            assert_eq!(resolver.calls.load(Ordering::SeqCst), 1);
            assert_eq!(remote.connections.load(Ordering::SeqCst), 0, "{address}");
        }
    }
}

#[tokio::test]
async fn blocks_additional_networks_and_mapped_aliases() {
    let client = client();
    for (address, network) in [
        ("8.8.8.8", "8.8.8.0/24"),
        ("::ffff:8.8.8.8", "8.8.8.0/24"),
        ("::ffff:8.8.8.8", "::ffff:8.8.8.0/120"),
        ("2606:4700:4700::1111", "2606:4700::/32"),
    ] {
        let service = connector(Config {
            resolver: Answers::fixed(address),
            blocked_networks: vec![network.parse().unwrap()],
            ..Config::default()
        })
        .await;
        let response = forward(&client, service.address, "https://remote.example/mcp").await;
        let result: Value = response.json().await.unwrap();
        assert_eq!(result["outcome"], "blocked_address", "{address}");
    }
}

#[tokio::test]
async fn rebinding_rechecked_per_connection() {
    let proxy = RejectingProxy::start().await;
    let resolver = Answers::new(vec![
        vec!["8.8.8.8".parse().unwrap()],
        vec!["127.0.0.1".parse().unwrap()],
    ]);
    let service = connector(Config {
        resolver: resolver.clone(),
        proxy: Some(format!("http://{}", proxy.server.address).parse().unwrap()),
        ..Config::default()
    })
    .await;
    let client = client();
    let first = forward(&client, service.address, "https://remote.example/mcp").await;
    let first: Value = first.json().await.unwrap();
    assert_eq!(first["outcome"], "proxy_unavailable");
    let second = forward(&client, service.address, "https://remote.example/mcp").await;
    let second: Value = second.json().await.unwrap();
    assert_eq!(second["outcome"], "blocked_address");
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 2);
    assert_eq!(proxy.server.connections.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn direct_connection_is_not_reused_after_dns_changes() {
    let remote = serve(Router::new().route("/mcp", get(|| async { "first connection" }))).await;
    let resolver = Answers::new(vec![
        vec!["127.0.0.1".parse().unwrap()],
        vec!["127.0.0.2".parse().unwrap()],
    ]);
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: resolver.clone(),
        blocked_networks: vec!["127.0.0.2/32".parse().unwrap()],
        ..Config::default()
    })
    .await;
    let target = format!("http://remote.example:{}/mcp", remote.address.port());
    let client = client();
    let first = forward(&client, service.address, &target).await;
    assert_eq!(first.text().await.unwrap(), "first connection");
    let second = forward(&client, service.address, &target).await;
    let second: Value = second.json().await.unwrap();
    assert_eq!(second["outcome"], "blocked_address");
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 2);
    assert_eq!(remote.connections.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn proxy_prechecks_every_target_answer_before_connecting() {
    let proxy = RejectingProxy::start().await;
    let service = connector(Config {
        resolver: Answers::new(vec![vec![
            "8.8.8.8".parse().unwrap(),
            "127.0.0.1".parse().unwrap(),
        ]]),
        proxy: Some(format!("http://{}", proxy.server.address).parse().unwrap()),
        ..Config::default()
    })
    .await;
    let response = forward(&client(), service.address, "https://remote.example/mcp").await;
    let result: Value = response.json().await.unwrap();
    assert_eq!(result["outcome"], "blocked_address");
    assert_eq!(proxy.server.connections.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn public_ipv4_and_ipv6_proxy_requests_keep_target_hostname() {
    let proxy = RejectingProxy::start().await;
    for address in ["8.8.8.8", "::ffff:8.8.8.8", "2606:4700:4700::1111"] {
        let service = connector(Config {
            resolver: Answers::fixed(address),
            proxy: Some(format!("http://{}", proxy.server.address).parse().unwrap()),
            ..Config::default()
        })
        .await;
        let response = forward(
            &client(),
            service.address,
            "https://remote.example:8443/mcp",
        )
        .await;
        let result: Value = response.json().await.unwrap();
        assert_eq!(result["outcome"], "proxy_unavailable");
    }
    assert_eq!(proxy.server.connections.load(Ordering::SeqCst), 3);
    for request in proxy.requests.lock().unwrap().iter() {
        assert!(request.starts_with("CONNECT remote.example:8443 HTTP/1.1\r\n"));
    }
}
