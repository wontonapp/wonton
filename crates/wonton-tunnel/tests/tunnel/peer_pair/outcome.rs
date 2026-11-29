//! 扫码方来问结果：等待中、已同意（附出码方的身份）、已拒绝、不认识这条请求。

use std::sync::Arc;

use iroh::SecretKey;
use wonton_tunnel::peer_pair::{PeerIdentity, PeerReply, ask_outcome};

use super::common::{Issuer, Scanner};
use super::servers::{addr_for, scan_server, scanner_identity, start};
use crate::support::{Timeouts, loopback_endpoint};

/// 扫码方来问结果：等待中、已同意（附出码方的身份）、已拒绝、不认识这条请求。
#[tokio::test]
async fn asking_for_the_outcome_reports_pending_approved_declined_and_unknown() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner = start(Arc::new(Scanner::default())).await;
    let stranger = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Default).await;

    // 还没扫过：不认识。
    let reply = ask_outcome(scanner.endpoint(), addr_for(issuer.id, &issuer.addrs))
        .await
        .unwrap();
    assert_eq!(reply, PeerReply::UnknownRequest);

    scan_server(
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
    let reply = ask_outcome(scanner.endpoint(), addr_for(issuer.id, &issuer.addrs))
        .await
        .unwrap();
    assert_eq!(reply, PeerReply::Pending);

    *issuer_state.answer.lock().unwrap() = Some(true);
    let reply = ask_outcome(scanner.endpoint(), addr_for(issuer.id, &issuer.addrs))
        .await
        .unwrap();
    let PeerReply::Approved { identity } = reply else {
        panic!("应是已同意，实际 {reply:?}");
    };
    assert_eq!(identity.server_name, "issuer.example");

    *issuer_state.answer.lock().unwrap() = Some(false);
    let reply = ask_outcome(&stranger, addr_for(issuer.id, &issuer.addrs))
        .await
        .unwrap();
    assert_eq!(reply, PeerReply::Declined);

    // 别的 endpoint 来问、主人又还没回答：它没发过请求。
    *issuer_state.answer.lock().unwrap() = None;
    let reply = ask_outcome(&stranger, addr_for(issuer.id, &issuer.addrs))
        .await
        .unwrap();
    assert_eq!(reply, PeerReply::UnknownRequest);
    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}
