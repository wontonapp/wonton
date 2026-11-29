//! 拒绝的请求：不认识的名字、不支持的端口、开头不是 CONNECT，各自回对应的状态并计数。

use iroh::SecretKey;
use tokio::{io::AsyncWriteExt, net::TcpStream};
use wonton_tunnel::federation::OutboundErrors;

use super::common::{B_NAME, closed_after, connect, lookup_from, pairings, read_status};
use super::peer::TestPeer;

/// 服务器名不认识：回 403 后关闭，转发器记下原因，状态表里没有这个服务器。
#[tokio::test]
async fn refuses_connects_to_unknown_server_names() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let (tcp, status) = connect(a.listen, "stranger.example.internal:8448").await;
    assert_eq!(status, 403);
    closed_after(tcp).await;
    assert_eq!(a.forwarder().outbound_errors().unknown_server, 1);
    assert!(a.states.borrow().is_empty());
}

/// 不支持的端口回 502；不计入出站错误，也不碰对方。
#[tokio::test]
async fn answers_bad_gateway_for_other_ports() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    table
        .lock()
        .unwrap()
        .insert(B_NAME.to_owned(), (b.id, b.addr.clone()));
    a.server_allowlist.allow(b.id);
    b.server_allowlist.allow(a.id);
    let (tcp, status) = connect(a.listen, &format!("{B_NAME}:9448")).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    assert_eq!(a.forwarder().outbound_errors(), OutboundErrors::default());
    assert_eq!(b.upstream.connections(), 0);
}

/// 连接开头不是 CONNECT（这里是一段 TLS 记录）：回 400 后关闭并计数。
#[tokio::test]
async fn refuses_connections_without_a_connect_request() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    for opening in [
        &b"\x16\x03\x01\x00\x02\x01\x00\r\n\r\n"[..],
        b"GET / HTTP/1.1\r\nHost: b.example.internal\r\n\r\n",
        b"CONNECT b.example.internal HTTP/1.1\r\n\r\n",
    ] {
        let mut tcp = TcpStream::connect(a.listen).await.unwrap();
        tcp.write_all(opening).await.unwrap();
        assert_eq!(read_status(&mut tcp).await, 400, "{opening:?}");
        closed_after(tcp).await;
    }
    assert_eq!(a.forwarder().outbound_errors().invalid_request, 3);
}
