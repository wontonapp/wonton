//! 握手两边都过时的完整转发。

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

use super::{
    client::{connect, tuwunel_tls},
    common::{
        B_NAME, PAYLOAD, REPLY, TEST_CA, cert_for, pinned_to, server_acceptor, start_forwarder,
    },
    peer::TlsPeer,
};
use crate::support::WAIT;

/// 两端握手都过：本机 Tuwunel 验 CA 签的证书，核心验对端的钉证书，字节原样转发。
#[tokio::test]
async fn terminates_tls_when_the_pin_matches() {
    let ca = TEST_CA.with(|ca| ca.clone());
    let (leaf, key) = cert_for(B_NAME).unwrap();
    let peer = TlsPeer::start(server_acceptor(vec![leaf.clone()], key).unwrap()).await;
    let forwarder = start_forwarder(&peer, pinned_to(&leaf)).await;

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
