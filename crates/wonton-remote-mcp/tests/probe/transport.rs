//! 连不上远端：DNS、TLS、拒绝连接、超时和代理不可用。

use std::{io, net::IpAddr, sync::Arc, time::Instant};

use serde_json::json;
use tokio::net::TcpSocket;
use wonton_remote_mcp::{Config, ResolveFuture, Resolver};

use super::common::{PROBE_BUDGET, PROBE_LIMIT};
use super::probe_support::{Options, Server, config, probe};

/// 127.0.0.1 上一个保证没人能接管的端口：socket 只 bind 不 listen，存活期间端口归我们；
/// 没有 listener 收连接，内核直接回 RST，连接结果就是“被拒绝”。
fn refused_address() -> (std::net::SocketAddr, TcpSocket) {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let address = socket.local_addr().unwrap();
    (address, socket)
}

struct FailingResolver;
impl Resolver for FailingResolver {
    fn resolve(&self, _: &str) -> ResolveFuture {
        Box::pin(async {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "private-dns-message",
            ))
        })
    }
}

#[tokio::test]
async fn probe_dns_failure_unreachable() {
    let config = Config {
        resolver: Arc::new(FailingResolver),
        ..Config::default()
    };
    let result = probe(
        "https://remote.example.com/private-url-secret",
        config,
        "none",
        json!({}),
    )
    .await;
    assert_eq!(result["outcome"], "unreachable");
    assert!(!result.to_string().contains("private-dns-message"));
    assert!(!result.to_string().contains("private-url-secret"));
    assert!(!result.to_string().contains("remote.example.com"));
}

#[tokio::test]
async fn probe_tls_failure_unreachable() {
    // A real TCP listener serving plaintext HTTP cannot complete a TLS handshake.
    let remote = Server::remote(Options::default()).await;
    let url = remote.url.replacen("http://", "https://", 1);
    let result = probe(&url, config(), "none", json!({})).await;
    assert_eq!(result["outcome"], "unreachable");
}

#[tokio::test]
async fn probe_connection_refused_unreachable() {
    let (address, _socket) = refused_address();
    let url = format!("http://{address}/mcp?token=private-url-secret");
    let result = probe(&url, config(), "none", json!({})).await;
    assert_eq!(result["outcome"], "unreachable");
    assert!(!result.to_string().contains("private-url-secret"));
}

#[tokio::test]
async fn probe_timeout_unreachable() {
    let remote = Server::remote(Options {
        delay_method: Some("initialize"),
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
}

#[tokio::test]
async fn probe_proxy_down_is_proxy_unavailable() {
    let (address, _socket) = refused_address();
    let proxy = format!("http://{address}").parse().unwrap();
    let config = Config {
        proxy: Some(proxy),
        resolver: Arc::new(PublicResolver),
        ..Config::default()
    };
    let result = probe(
        "https://remote.example.com/private-url-secret",
        config,
        "none",
        json!({}),
    )
    .await;
    assert_eq!(result["outcome"], "proxy_unavailable");
    assert!(!result.to_string().contains("private-url-secret"));
}

struct PublicResolver;
impl Resolver for PublicResolver {
    fn resolve(&self, _: &str) -> ResolveFuture {
        Box::pin(async { Ok(vec![IpAddr::from([93, 184, 216, 34])]) })
    }
}
