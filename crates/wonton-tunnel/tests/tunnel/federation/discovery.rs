//! 按名字的 443 发现：可联邦的服务器名转到它的发现端口，私有的和未配对的不从 443 走。

use iroh::SecretKey;
use wonton_tunnel::federation::OutboundErrors;

use super::common::{
    B_NAME, REPLY, closed_after, connect, federate, federate_on_port, lookup_from, pair_quietly,
    pairings,
};
use super::peer::TestPeer;

#[tokio::test]
async fn forwards_named_server_discovery_on_port_443() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_quietly(&a, &b, &table);

    let payload = b"GET /.well-known/matrix/server HTTP/1.1\r\n\r\n";
    let reply = federate_on_port(a.listen, B_NAME, 443, payload).await;
    assert_eq!(b.upstream.received(), payload);
    assert_eq!(b.upstream.connections(), 1);
    assert_eq!(reply, REPLY);
    assert_eq!(a.forwarder().outbound_errors(), OutboundErrors::default());
}

#[tokio::test]
async fn refuses_private_server_discovery_but_forwards_its_federation_port() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let private_name = "b.wonton.internal";
    table
        .lock()
        .unwrap()
        .insert(private_name.to_owned(), (b.id, b.addr.clone()));
    a.server_allowlist.allow(b.id);
    b.server_allowlist.allow(a.id);

    let (tcp, status) = connect(a.listen, &format!("{private_name}:443")).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    assert_eq!(a.forwarder().outbound_errors(), OutboundErrors::default());
    assert!(a.states.borrow().is_empty());
    assert_eq!(b.upstream.connections(), 0);

    let reply = federate(a.listen, private_name, b"private-federation").await;
    assert_eq!(reply, REPLY);
    assert_eq!(b.upstream.received(), b"private-federation");
}

#[tokio::test]
async fn refuses_unknown_server_discovery_without_using_another_pairing() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_quietly(&a, &b, &table);

    let (tcp, status) = connect(a.listen, "stranger.example.internal:443").await;
    assert_eq!(status, 403);
    closed_after(tcp).await;
    assert_eq!(a.forwarder().outbound_errors().unknown_server, 1);
    assert_eq!(a.forwarder().outbound_errors().invalid_request, 0);
    assert!(a.states.borrow().is_empty());
    assert_eq!(b.upstream.connections(), 0);
}
