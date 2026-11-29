//! 转发本身：CONNECT 进来的字节原样穿过隧道到对方上游，一个服务器名只转到它绑定的 endpoint。

use iroh::SecretKey;
use wonton_tunnel::federation::PeerStatus;

use super::common::{B_NAME, C_NAME, REPLY, federate, lookup_from, pair_a_to_b, pairings};
use super::peer::TestPeer;

/// 两台互在名单里：A 的本机 Tuwunel CONNECT 到 B 的联邦端口后发任意字节，B 的上游原样收到，
/// 回的字节 A 也原样收到。
#[tokio::test]
async fn forwards_a_connect_to_the_paired_server() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_a_to_b(&a, &b, &table, &[0xde, 0xad, 0xbe, 0xef]).await;
    // 共享连接：再来一条连接走同一条 iroh 连接，B 的上游各自收到自己的字节。
    let reply = federate(a.listen, B_NAME, b"second").await;
    assert_eq!(
        b.upstream.received(),
        [&[0xde, 0xad, 0xbe, 0xef][..], b"second"].concat()
    );
    assert_eq!(reply, REPLY);
}

/// 一个服务器名只会被转到它绑定的 endpoint ID（ADR-0050“代价与风险”）：CONNECT C 的连接到 C，
/// B 一条连接都收不到；CONNECT B 的连接到 B。
#[tokio::test]
async fn routes_a_server_name_only_to_its_bound_endpoint() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let c = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    table.lock().unwrap().extend([
        (B_NAME.to_owned(), (b.id, b.addr.clone())),
        (C_NAME.to_owned(), (c.id, c.addr.clone())),
    ]);
    a.server_allowlist.allow(b.id);
    a.server_allowlist.allow(c.id);
    b.server_allowlist.allow(a.id);
    c.server_allowlist.allow(a.id);

    let reply = federate(a.listen, C_NAME, b"to-c").await;
    assert_eq!(c.upstream.received(), b"to-c");
    assert_eq!(b.upstream.connections(), 0);
    assert_eq!(reply, REPLY);
    a.wait_for(C_NAME, |status| *status == PeerStatus::Connected)
        .await;

    let reply = federate(a.listen, B_NAME, b"to-b").await;
    assert_eq!(b.upstream.received(), b"to-b");
    assert_eq!(c.upstream.connections(), 1);
    assert_eq!(reply, REPLY);
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
}
