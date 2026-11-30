//! 生产配置：读大小写代理变量和额外网段、代理不通按不可用报、坏的代理和网段拒绝启动，裸配置不读环境。

use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use serde_json::Value;
use tokio::net::TcpListener;
use wonton_remote_mcp::{AddressPolicy, Config};

use super::network_support;
use super::network_support::{Answers, Binary, client, connector, forward, serve};

#[tokio::test]
async fn proxy_down_is_proxy_unavailable() {
    if std::env::var("WONTON_REMOTE_MCP_TEST_ENV").ok().as_deref()
        != Some("proxy_down_is_proxy_unavailable")
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        network_support::isolated_test(
            "proxy_down_is_proxy_unavailable",
            &[("HTTPS_PROXY", &format!("http://{address}"))],
        )
        .await;
        return;
    }
    let mut config = Config::production().unwrap();
    assert!(config.proxy.is_some());
    config.resolver = Answers::fixed("8.8.8.8");
    let service = connector(config).await;
    let response = forward(&client(), service.address, "https://remote.example/mcp").await;
    let result: Value = response.json().await.unwrap();
    assert_eq!(result["outcome"], "proxy_unavailable");
}

#[tokio::test]
async fn main_has_no_relaxed_mode() {
    let remote = serve(Router::new().route("/mcp", get(|| async { "must not connect" }))).await;
    let binary = Binary::start(&[
        ("WONTON_REMOTE_MCP_ALLOW_PRIVATE", "1"),
        ("WONTON_REMOTE_MCP_INSECURE", "1"),
        ("WONTON_REMOTE_MCP_ADDRESS_POLICY", "allow_private"),
        ("WONTON_REMOTE_MCP_RELAXED", "true"),
    ])
    .await;
    let target = format!("https://127.0.0.1:{}/mcp", remote.address.port());
    let response = forward(&client(), binary.address, &target).await;
    let result: Value = response.json().await.unwrap();
    assert_eq!(result["outcome"], "blocked_address");
    assert_eq!(remote.connections.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn production_rejects_invalid_proxy_and_extra_subnet_configuration() {
    for (name, value) in [
        ("HTTPS_PROXY", "not-a-proxy"),
        ("https_proxy", "socks5://127.0.0.1:1080"),
        ("HTTPS_PROXY", "http://127.0.0.1:8080/private?secret=value"),
        (
            "WONTON_REMOTE_MCP_BLOCKED_NETWORKS",
            "10.0.0.0/8,not-a-network",
        ),
        ("WONTON_REMOTE_MCP_BLOCKED_NETWORKS", ""),
    ] {
        let mut child = Binary::command()
            .env("WONTON_REMOTE_MCP_LISTEN", "127.0.0.1:0")
            .env(name, value)
            .spawn()
            .unwrap();
        let exit = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(status) = child.try_wait().unwrap() {
                    break status;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        if exit.is_err() {
            child.kill().unwrap();
            child.wait().unwrap();
        }
        assert!(!exit.unwrap().success(), "{name}");
    }
}

#[tokio::test]
async fn default_config_ignores_environment_proxies() {
    if std::env::var("WONTON_REMOTE_MCP_TEST_ENV").ok().as_deref()
        != Some("default_config_ignores_environment_proxies")
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        network_support::isolated_test(
            "default_config_ignores_environment_proxies",
            &[
                ("HTTPS_PROXY", &proxy),
                ("HTTP_PROXY", &proxy),
                ("ALL_PROXY", &proxy),
                ("NO_PROXY", ""),
            ],
        )
        .await;
        return;
    }
    let remote = serve(Router::new().route("/mcp", get(|| async { "direct" }))).await;
    let service = connector(Config {
        address_policy: AddressPolicy::AllowPrivate,
        resolver: Answers::fixed("127.0.0.1"),
        ..Config::default()
    })
    .await;
    let target = format!("http://unresolvable.invalid:{}/mcp", remote.address.port());
    let response = forward(&client(), service.address, &target).await;
    assert_eq!(response.text().await.unwrap(), "direct");
}

#[tokio::test]
async fn production_reads_lowercase_proxy_and_extra_networks() {
    if std::env::var("WONTON_REMOTE_MCP_TEST_ENV").ok().as_deref()
        != Some("production_reads_lowercase_proxy_and_extra_networks")
    {
        network_support::isolated_test(
            "production_reads_lowercase_proxy_and_extra_networks",
            &[
                ("https_proxy", "http://127.0.0.1:12345"),
                (
                    "WONTON_REMOTE_MCP_BLOCKED_NETWORKS",
                    "8.8.8.0/24, 2606:4700::/32",
                ),
            ],
        )
        .await;
        return;
    }
    let mut config = Config::production().unwrap();
    assert_eq!(config.address_policy, AddressPolicy::PublicOnly);
    assert_eq!(
        config.proxy.as_ref().unwrap().as_str(),
        "http://127.0.0.1:12345/"
    );
    assert_eq!(config.blocked_networks.len(), 2);
    config.resolver = Answers::fixed("8.8.8.8");
    let service = connector(config).await;
    let response = forward(&client(), service.address, "https://remote.example/mcp").await;
    let result: Value = response.json().await.unwrap();
    assert_eq!(result["outcome"], "blocked_address");
}
