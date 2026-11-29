//! 有钉记录时的拒绝：错的钥匙、别的名字、链能过但 SPKI 不同、叶过期、钉列表被清空。

use std::sync::Arc;

use rcgen::KeyPair;
use tokio_rustls::rustls::pki_types::PrivatePkcs8KeyDer;
use wonton_tunnel::federation::{PeerStatus, PeerVerification};

use super::{
    client::{closed_after, connect},
    common::{
        B_NAME, C_NAME, PeerPins, TEST_CA, cert_for, expired_leaf_signed_by_ca, leaf_params,
        pinned_to, server_acceptor, start_forwarder, wait_offline,
    },
    peer::TlsPeer,
};

/// 对端出示的是另一把钥匙的证书：根库里有钉的叶，但 SPKI 对不上，回 502 并记离线。
#[tokio::test]
async fn rejects_a_certificate_with_the_wrong_pin() {
    let (served, key) = cert_for(B_NAME).unwrap();
    let (pinned, _) = cert_for(B_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![served], key).unwrap()).await;
    let forwarder = start_forwarder(&peer, pinned_to(&pinned)).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    let status = wait_offline(&forwarder, B_NAME).await;
    let PeerStatus::Offline { last_error, .. } = status else {
        panic!("不是离线状态：{status:?}");
    };
    assert_eq!(last_error.code(), "peer-certificate");
    assert_eq!(forwarder.outbound_errors().tls_failed, 1);
}

/// 证书就是钉的那张，但名字不是 CONNECT 的目标：照样失败。
#[tokio::test]
async fn rejects_a_certificate_for_another_name() {
    let (leaf, key) = cert_for(C_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf.clone()], key).unwrap()).await;
    let forwarder = start_forwarder(&peer, pinned_to(&leaf)).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    let status = wait_offline(&forwarder, B_NAME).await;
    let PeerStatus::Offline { last_error, .. } = status else {
        panic!("不是离线状态：{status:?}");
    };
    assert_eq!(last_error.code(), "peer-certificate");
}

/// 钉的是 CA 时链能过、叶的 SPKI 却不同：证明根库之外确实单独比了 SPKI。
#[tokio::test]
async fn rejects_a_chain_that_validates_but_has_another_spki() {
    let ca = TEST_CA.with(|ca| ca.clone());
    let key = KeyPair::generate().unwrap();
    let leaf = leaf_params(B_NAME)
        .unwrap()
        .signed_by(&key, &ca.issuer)
        .unwrap();
    let acceptor = server_acceptor(
        vec![leaf.der().clone(), ca.cert.clone()],
        PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
    )
    .unwrap();
    let peer = TlsPeer::start(acceptor).await;
    let forwarder = start_forwarder(&peer, pinned_to(&ca.cert.clone())).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    let PeerStatus::Offline { last_error, .. } = wait_offline(&forwarder, B_NAME).await else {
        panic!("不是离线状态");
    };
    assert_eq!(last_error.code(), "peer-certificate");
    assert!(
        format!("{last_error}").contains("does not match the pinned key"),
        "{last_error}"
    );
}

/// 钉住的链上叶过期：握手失败并报“过期”，不放行。
#[tokio::test]
async fn rejects_an_expired_peer_certificate_under_a_pin() {
    let ca = TEST_CA.with(|ca| ca.clone());
    let peer = TlsPeer::start(expired_leaf_signed_by_ca(&ca, B_NAME)).await;
    let forwarder = start_forwarder(&peer, pinned_to(&ca.cert.clone())).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    let PeerStatus::Offline { last_error, .. } = wait_offline(&forwarder, B_NAME).await else {
        panic!("不是离线状态");
    };
    assert!(format!("{last_error}").contains("expired"), "{last_error}");
}

/// `Pinned` 是空列表（pin 记录坏了被清空）：根库空，fail-closed 回 502。
#[tokio::test]
async fn rejects_when_the_pin_list_is_empty() {
    let (leaf, key) = cert_for(B_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf], key).unwrap()).await;
    let empty: PeerPins = Arc::new(|_: &str| Some(PeerVerification::Pinned(Vec::new())));
    let forwarder = start_forwarder(&peer, empty).await;

    let (tcp, status) = connect(forwarder.listen_addr(), B_NAME).await;
    assert_eq!(status, 502);
    closed_after(tcp).await;
    assert_eq!(forwarder.outbound_errors().tls_failed, 1);
}
