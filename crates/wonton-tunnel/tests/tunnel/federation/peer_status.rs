//! 对方名单和在线状态的变化：被移出名单、加回来、对方停掉和回来，以及退避中的请求和之后的重连。

use std::time::Duration;

use iroh::SecretKey;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};
use wonton_tunnel::federation::PeerStatus;

use super::common::{B_NAME, REPLY, connect, federate, lookup_from, pair_a_to_b, pairings};
use super::peer::TestPeer;
use crate::support::WAIT;

/// B 把 A 移出名单：A 的状态变成 RemovedByPeer。
#[tokio::test]
async fn reports_removed_by_peer_when_the_peer_revokes_us() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_a_to_b(&a, &b, &table, b"before").await;
    b.server_allowlist.revoke(&a.id);
    a.wait_for(B_NAME, |status| *status == PeerStatus::RemovedByPeer)
        .await;
}

/// B 把 A 移出名单又加回：A 在一个探活周期内回到 Connected，下一次联邦请求成功。
/// 这是 `PeerStatus::RemovedByPeer` 的承诺（对方的名单恢复后自动恢复），#222 的回归。
#[tokio::test]
async fn recovers_connected_when_the_peer_adds_us_back() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_a_to_b(&a, &b, &table, b"before").await;
    b.server_allowlist.revoke(&a.id);
    a.wait_for(B_NAME, |status| *status == PeerStatus::RemovedByPeer)
        .await;
    b.server_allowlist.allow(a.id);
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
    let reply = federate(a.listen, B_NAME, b"after").await;
    assert_eq!(reply, REPLY);
    assert_eq!(b.upstream.received(), [&b"before"[..], b"after"].concat());
}

/// B 停掉后 A 变 Offline；回来后 A 恢复 Connected。
#[tokio::test]
async fn goes_offline_when_the_peer_stops_and_recovers_when_it_returns() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let mut b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_a_to_b(&a, &b, &table, b"before").await;
    b.stop().await;
    a.wait_for(B_NAME, |status| {
        matches!(status, PeerStatus::Offline { .. })
    })
    .await;
    b.restart().await;
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
}

/// B 停掉后，撞上退避的联邦请求立刻 502，不替本机 Tuwunel 等退避中的建连（它自己会重试）；
/// B 回来后 TunnelClient 自动重连，重试的请求成功（ADR-0032 的重连职责不变）。
#[tokio::test]
async fn request_during_backoff_fails_at_once_and_a_later_one_reconnects() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    let mut b = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    pair_a_to_b(&a, &b, &table, b"before").await;
    b.stop().await;
    a.wait_for(B_NAME, |status| {
        matches!(status, PeerStatus::Offline { .. })
    })
    .await;
    // B 停着：退避里的请求立刻 502，撞上正在跑的那次建连的请求等它失败（本机回环上约 3 秒）。
    // 连发几次，至少有一次是退避里立刻回来的，而不是每次都等退避结束加一次建连（最多 15 秒）。
    let mut fastest: Option<Duration> = None;
    timeout(WAIT, async {
        for _ in 0..5 {
            let began = std::time::Instant::now();
            let (_, status) = connect(a.listen, &format!("{B_NAME}:8448")).await;
            let took = began.elapsed();
            assert_eq!(status, 502, "停着的对方没有回 502，等了 {took:?}");
            fastest = Some(match fastest {
                Some(fastest) if fastest < took => fastest,
                _ => took,
            });
            if fastest.is_some_and(|fastest| fastest < Duration::from_secs(1)) {
                break;
            }
        }
    })
    .await
    .expect("B 停着时请求一直不回 502");
    let fastest = fastest.expect("至少发了一次请求");
    assert!(
        fastest < Duration::from_secs(1),
        "退避里的请求没有一次是立刻失败的，最快 {fastest:?}（应远小于 15 秒）"
    );
    b.restart().await;
    let reply = timeout(WAIT, async {
        loop {
            let (mut tcp, status) = connect(a.listen, &format!("{B_NAME}:8448")).await;
            if status == 200 {
                tcp.write_all(b"after").await.unwrap();
                tcp.shutdown().await.unwrap();
                let mut reply = Vec::new();
                tcp.read_to_end(&mut reply).await.unwrap();
                return reply;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("退避结束后重试的请求仍然失败");
    assert_eq!(reply, REPLY);
    assert_eq!(b.upstream.received(), [&b"before"[..], b"after"].concat());
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
}
