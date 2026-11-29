//! 待钉（TOFU）时的校验与放行：只校名字、过期窗口、有效期，以及握手成功时把叶交给 TOFU 回调。

use std::sync::{Arc, Mutex};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};
use wonton_tunnel::federation::{PeerStatus, PeerVerification, PinSeen};

use super::{
    client::{closed_after, connect, tuwunel_tls},
    common::{
        B_NAME, C_NAME, PAYLOAD, PeerPins, REPLY, TEST_CA, cert_for, expired_leaf, pending,
        server_acceptor, start_forwarder, start_forwarder_with, unknown, wait_offline,
    },
    peer::TlsPeer,
};
use crate::support::WAIT;

/// 旧记录没有 pin：只校名字，自签证书照常放行。
#[tokio::test]
async fn accepts_any_certificate_for_the_name_when_pending() {
    let ca = TEST_CA.with(|ca| ca.clone());
    let (leaf, key) = cert_for(B_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf], key).unwrap()).await;
    let forwarder = start_forwarder(&peer, pending()).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 200);
    let mut tls = tuwunel_tls(&ca, B_NAME, tcp).await;
    tls.write_all(PAYLOAD).await.unwrap();
    tls.shutdown().await.unwrap();
    let mut reply = Vec::new();
    timeout(WAIT, tls.read_to_end(&mut reply))
        .await
        .expect("等待回应超时")
        .unwrap();
    assert_eq!(reply, REPLY);
    assert_eq!(peer.recorded(), PAYLOAD);
    assert_eq!(forwarder.outbound_errors().tls_failed, 0);
}

/// 待钉时名字仍然要校：证书是 C 的，CONNECT 的是 B，失败。记录查不到也按待钉缺省走。
#[tokio::test]
async fn rejects_another_name_when_pending() {
    let (leaf, key) = cert_for(C_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf], key).unwrap()).await;
    let forwarder = start_forwarder(&peer, unknown()).await;
    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
}

/// 待钉也看有效期：过期叶不放行。
#[tokio::test]
async fn rejects_an_expired_peer_certificate_when_pending() {
    let (leaf, key) = expired_leaf(B_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf], key).unwrap()).await;
    let forwarder = start_forwarder(&peer, pending()).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    let PeerStatus::Offline { last_error, .. } = wait_offline(&forwarder, B_NAME).await else {
        panic!("不是离线状态");
    };
    assert!(format!("{last_error}").contains("expired"), "{last_error}");
}

/// 待钉窗口已经到期：仍然放行（如实报“对端还没升级”），不直接断。
#[tokio::test]
async fn accepts_by_name_when_the_pending_window_expired() {
    let ca = TEST_CA.with(|ca| ca.clone());
    let (leaf, key) = cert_for(B_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf], key).unwrap()).await;
    let expired: PeerPins = Arc::new(|_: &str| {
        Some(PeerVerification::Pending {
            since_version: Some("0.8.0".to_owned()),
            expired: true,
        })
    });
    let forwarder = start_forwarder(&peer, expired).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 200);
    let mut tls = tuwunel_tls(&ca, B_NAME, tcp).await;
    tls.write_all(PAYLOAD).await.unwrap();
    tls.shutdown().await.unwrap();
}

/// 待钉握手成功时把对方的叶交给 TOFU 回调（核心据此钉住，不用等配对通道送证书）。
#[tokio::test]
async fn a_pending_handshake_hands_the_peer_leaf_to_the_tofu_sink() {
    let ca = TEST_CA.with(|ca| ca.clone());
    let (leaf, key) = cert_for(B_NAME).unwrap();
    let leaf_der = leaf.clone();
    let peer = TlsPeer::start(server_acceptor(vec![leaf], key).unwrap()).await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink: PinSeen = {
        let seen = seen.clone();
        Arc::new(move |name: &str, der: Vec<u8>| {
            seen.lock().unwrap().push((name.to_owned(), der));
        })
    };
    let forwarder = start_forwarder_with(&peer, pending(), Some(sink)).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 200);
    let mut tls = tuwunel_tls(&ca, B_NAME, tcp).await;
    tls.write_all(PAYLOAD).await.unwrap();
    tls.shutdown().await.unwrap();
    timeout(WAIT, async {
        while seen.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("等待 TOFU 回调超时");
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen[0].0, B_NAME);
    assert_eq!(seen[0].1, leaf_der.as_ref());
}
