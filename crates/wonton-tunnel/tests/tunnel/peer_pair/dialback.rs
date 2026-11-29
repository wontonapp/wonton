//! 出码方靠扫码请求里的地址回连。

use std::sync::Arc;

use wonton_tunnel::peer_pair::{PeerIdentity, PeerPairingCode, PeerReply};

use super::common::{Issuer, Scanner};
use super::servers::{code_for, scan_server, scanner_identity, start};

/// 出码方靠扫码请求里的地址回连。
#[tokio::test]
async fn the_issuer_dials_back_through_the_addresses_from_the_scan() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner = start(Arc::new(Scanner::default())).await;

    let code = code_for(&issuer, issuer_state.token.clone());
    let parsed = PeerPairingCode::parse(&code.to_uri()).unwrap();
    assert_eq!(parsed, code);
    assert_eq!(parsed.server_addr().id, issuer.id);

    let reply = scan_server(
        &scanner,
        &issuer,
        issuer_state.token.clone(),
        PeerIdentity {
            addrs: scanner.addrs.clone(),
            ..scanner_identity()
        },
    )
    .await
    .unwrap();
    assert!(matches!(reply, PeerReply::AwaitingApproval { .. }));
    {
        let scanned = issuer_state.scanned.lock().unwrap();
        assert_eq!(scanned[0].0, scanner.id, "扫码方身份来自 QUIC 握手");
        assert_eq!(scanned[0].1.addrs, scanner.addrs, "回连地址来自扫码请求");
    }
    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}
