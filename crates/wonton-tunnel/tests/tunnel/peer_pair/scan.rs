//! 扫对方的码：收下并等主人同意、同一张码再扫只更新那一条、令牌不对和拒绝过的服务器被区分开。

use std::sync::Arc;

use iroh::SecretKey;
use wonton_tunnel::peer_pair::{
    PeerIdentity, PeerPairToken, PeerRejectReason, PeerReply, deliver_decision,
};

use super::common::{Issuer, Scanner};
use super::servers::{addr_for, scan_server, scanner_identity, start};
use crate::support::{Timeouts, loopback_endpoint};

#[tokio::test]
async fn a_scan_gets_awaiting_approval_and_the_decision_reaches_only_the_scanned_endpoint() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner_state = Arc::new(Scanner::default());
    let scanner = start(scanner_state.clone()).await;

    // 扫码：出码方回了“等主人同意”，附自己的身份。
    scanner_state.expecting.lock().unwrap().push(issuer.id);
    let reply = scan_server(
        &scanner,
        &issuer,
        issuer_state.token.clone(),
        PeerIdentity {
            server_name: "scanner.example".to_owned(),
            owner_user_id: "@alice:scanner.example".to_owned(),
            owner_display_name: "Alice".to_owned(),
            relays: Vec::new(),
            addrs: scanner.addrs.clone(),
        },
    )
    .await
    .unwrap();
    let PeerReply::AwaitingApproval { identity } = reply else {
        panic!("应是等待同意，实际 {reply:?}");
    };
    assert_eq!(identity.server_name, "issuer.example");
    assert_eq!(identity.owner_display_name, "Alex");
    // 出码方记下了扫码方的身份和回连地址。
    let scanner_addr = {
        let scanned = issuer_state.scanned.lock().unwrap();
        let (scanner_id, scanner_ident) = &scanned[0];
        assert_eq!(*scanner_id, scanner.id, "扫码方身份来自 QUIC 握手");
        assert_eq!(scanner_ident.server_name, "scanner.example");
        addr_for(*scanner_id, &scanner_ident.addrs)
    };

    // 主人同意：结果送回扫码方。
    deliver_decision(
        issuer.endpoint(),
        scanner_addr.clone(),
        true,
        issuer_state.own_identity(),
    )
    .await
    .unwrap();
    {
        let decisions = scanner_state.decisions.lock().unwrap();
        assert_eq!(decisions.len(), 1);
        assert!(decisions[0].1, "应是同意");
        assert_eq!(decisions[0].2.server_name, "issuer.example");
    }

    // 别的 endpoint 冒充出码方送结果：扫码方不理，对方收到错误。
    let impostor = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Default).await;
    let error = deliver_decision(
        &impostor,
        scanner_addr,
        true,
        PeerIdentity {
            server_name: "impostor.example".to_owned(),
            owner_user_id: "@evil:impostor.example".to_owned(),
            owner_display_name: "Evil".to_owned(),
            relays: Vec::new(),
            addrs: Vec::new(),
        },
    )
    .await
    .unwrap_err();
    assert!(
        matches!(
            error,
            wonton_tunnel::TunnelError::TransportUnavailable { .. }
        ),
        "{error:?}"
    );
    assert_eq!(scanner_state.decisions.lock().unwrap().len(), 1);
    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}

/// 同一张码扫两次都收下，第二次只更新那一条请求，不新开一条。
#[tokio::test]
async fn the_same_code_scans_twice_and_updates_one_request() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner = start(Arc::new(Scanner::default())).await;

    for name in ["Alice", "改名了"] {
        let reply = scan_server(
            &scanner,
            &issuer,
            issuer_state.token.clone(),
            PeerIdentity {
                owner_display_name: name.to_owned(),
                addrs: scanner.addrs.clone(),
                ..scanner_identity()
            },
        )
        .await
        .unwrap();
        assert!(
            matches!(reply, PeerReply::AwaitingApproval { .. }),
            "{reply:?}"
        );
    }
    {
        let scanned = issuer_state.scanned.lock().unwrap();
        assert_eq!(scanned.len(), 1, "同一台服务器只有一条请求");
        assert_eq!(scanned[0].1.owner_display_name, "改名了");
    }
    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}

/// 令牌不对（对方拿的是重置前的码）：按 `code_revoked` 拒绝；拒绝过的服务器再扫直接说清。
#[tokio::test]
async fn a_wrong_token_and_a_rejected_scanner_are_told_apart() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner = start(Arc::new(Scanner::default())).await;

    let reply = scan_server(
        &scanner,
        &issuer,
        PeerPairToken::from_bytes([9; 16]),
        scanner_identity(),
    )
    .await
    .unwrap();
    assert!(matches!(
        reply,
        PeerReply::Error {
            reason: PeerRejectReason::CodeRevoked,
            ..
        }
    ));

    issuer_state.rejected.lock().unwrap().push(scanner.id);
    let reply = scan_server(
        &scanner,
        &issuer,
        issuer_state.token.clone(),
        scanner_identity(),
    )
    .await
    .unwrap();
    assert!(matches!(
        reply,
        PeerReply::Error {
            reason: PeerRejectReason::Rejected,
            ..
        }
    ));
    assert!(issuer_state.scanned.lock().unwrap().is_empty());

    // 已经配对过。
    issuer_state.rejected.lock().unwrap().clear();
    issuer_state
        .paired
        .lock()
        .unwrap()
        .push((SecretKey::generate().public(), "scanner.example".to_owned()));
    let reply = scan_server(
        &scanner,
        &issuer,
        issuer_state.token.clone(),
        scanner_identity(),
    )
    .await
    .unwrap();
    assert!(matches!(
        reply,
        PeerReply::Error {
            reason: PeerRejectReason::AlreadyPaired,
            ..
        }
    ));
    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}
