//! 主人的回答和删除通知送到扫码方；删除通知发到没有配对记录的 endpoint 也算成功。

use std::sync::Arc;

use iroh::SecretKey;
use wonton_tunnel::peer_pair::{PeerIdentity, deliver_decision, notify_removed};

use super::common::{Issuer, Scanner};
use super::servers::{addr_for, scan_server, scanner_identity, start};
use crate::support::{Timeouts, loopback_endpoint};

#[tokio::test]
async fn a_rejected_decision_and_a_removal_notice_reach_the_scanner() {
    let issuer_state = Arc::new(Issuer::new());
    let issuer = start(issuer_state.clone()).await;
    let scanner_state = Arc::new(Scanner::default());
    let scanner = start(scanner_state.clone()).await;

    scanner_state.expecting.lock().unwrap().push(issuer.id);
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
    let scanner_addr = {
        let scanned = issuer_state.scanned.lock().unwrap();
        addr_for(scanned[0].0, &scanned[0].1.addrs)
    };

    // 主人拒绝。
    deliver_decision(
        issuer.endpoint(),
        scanner_addr.clone(),
        false,
        issuer_state.own_identity(),
    )
    .await
    .unwrap();
    {
        let decisions = scanner_state.decisions.lock().unwrap();
        assert_eq!(decisions.len(), 1);
        assert!(!decisions[0].1, "应是拒绝");
    }

    // 删配对的通知。
    notify_removed(issuer.endpoint(), scanner_addr, "issuer.example")
        .await
        .unwrap();
    {
        let removed = scanner_state.removed.lock().unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].0, issuer.id, "通知的来源是握手认证过的对方");
        assert_eq!(removed[0].1, "issuer.example");
    }

    issuer.server.shutdown().await;
    scanner.server.shutdown().await;
}

/// 删除通知发到一台没有配对业务的 endpoint：协议层照样回 Ok，尽力而为。
#[tokio::test]
async fn a_removal_notice_to_a_server_without_any_record_still_succeeds() {
    let scanner_state = Arc::new(Scanner::default());
    let scanner = start(scanner_state.clone()).await;
    let stranger = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Default).await;
    notify_removed(
        &stranger,
        addr_for(scanner.id, &scanner.addrs),
        "someone.example",
    )
    .await
    .unwrap();
    assert_eq!(scanner_state.removed.lock().unwrap().len(), 1);
    scanner.server.shutdown().await;
}
