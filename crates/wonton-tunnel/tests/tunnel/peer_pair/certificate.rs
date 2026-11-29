//! 证书消息送到对方的处理方，来源是 QUIC 握手认证的 endpoint；回执照样带证书。

use std::sync::Arc;

use iroh::EndpointId;
use wonton_tunnel::peer_pair::{PeerCertificate, deliver_certificate};

use super::common::{Issuer, Scanner};
use super::servers::{addr_for, start};

/// 证书消息送到对方的处理方，来源是 QUIC 握手认证的 endpoint；回执照样带证书。
#[tokio::test]
async fn a_certificate_reaches_the_peer_handler() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner = start(Arc::new(Scanner::default())).await;
    let key = rcgen::KeyPair::generate().unwrap();
    let params = rcgen::CertificateParams::new(vec!["scanner.example".to_owned()]).unwrap();
    let certificate =
        PeerCertificate::from_der(params.self_signed(&key).unwrap().der().to_vec()).unwrap();

    deliver_certificate(
        scanner.endpoint(),
        addr_for(issuer.id, &issuer.addrs),
        certificate.clone(),
        false,
    )
    .await
    .unwrap();
    deliver_certificate(
        scanner.endpoint(),
        addr_for(issuer.id, &issuer.addrs),
        certificate.clone(),
        true,
    )
    .await
    .unwrap();

    {
        let received = issuer_state.certificates.lock().unwrap();
        assert_eq!(received.len(), 2);
        assert_eq!(received[0], (scanner.id, certificate.clone(), false));
        assert_eq_ack(&received[1], &scanner.id, &certificate);
    }
    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}

fn assert_eq_ack(
    received: &(EndpointId, PeerCertificate, bool),
    from: &EndpointId,
    certificate: &PeerCertificate,
) {
    assert_eq!(received.0, *from);
    assert_eq!(&received.1, certificate);
    assert!(received.2);
}
