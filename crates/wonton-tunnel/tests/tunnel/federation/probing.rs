//! 探活：配对了就自己开始，配对里新加的开始，删掉的停下。

use iroh::SecretKey;
use wonton_tunnel::federation::PeerStatus;

use super::common::{B_NAME, C_NAME, lookup_from, pair_quietly, pairings};
use super::peer::TestPeer;
use crate::support::{Timeouts, loopback_endpoint};

/// 只配对、没有任何出站流量：转发器自己建客户端开始探活，一个周期内状态就是 Connected，
/// 探活不走对方的上游。
#[tokio::test]
async fn probes_a_paired_server_without_any_outbound_traffic() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_quietly(&a, &b, &table);
    a.set_paired([B_NAME]);
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
    assert_eq!(b.upstream.connections(), 0, "探活不该碰上游");
}

/// 配对后新加的服务器马上开始探活；对方不在（endpoint 在，但没有联邦协议）时状态就是 Offline。
#[tokio::test]
async fn probes_a_server_added_to_the_pairing_later() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    // 只起了 endpoint、没挂联邦协议的空壳当“对方不在”。
    let ghost = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Short).await;
    let ghost_addr = ghost.addr();
    table
        .lock()
        .unwrap()
        .insert(C_NAME.to_owned(), (ghost_addr.id, ghost_addr));
    a.set_paired([C_NAME]);
    a.wait_for(C_NAME, |status| {
        matches!(status, PeerStatus::Offline { .. })
    })
    .await;
}

/// 配对删掉：这台服务器从状态表里消失，探活停下。
#[tokio::test]
async fn stops_probing_a_server_removed_from_the_pairing() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_quietly(&a, &b, &table);
    a.set_paired([B_NAME]);
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
    a.set_paired([]);
    a.wait_gone(B_NAME).await;
}
