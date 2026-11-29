//! 扫码的行为测试：码原样交给核心并刷新，失败按类别进状态。

use super::*;

/// 扫码成功：码原样交给核心，列表刷新后多出“等对方同意”的一条。
#[tokio::test]
async fn scanning_a_code_submits_it_and_refreshes_the_list() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, Vec::new()).await;

    let code = SecretString::new("wonton://peer?v=1&token=abc");
    rig.core.answer(
        Method::POST,
        PEERS_PATH,
        Canned(StatusCode::OK.as_u16(), "{}".into()),
    );
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![PeerRow {
                status: PeerStatus::AwaitingApproval,
                ..row("abc12345.wonton")
            }]),
        ),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::ScanPeerCode { code: code.clone() },
        })
        .unwrap();
    let view = wait_peers(&rig, |view| {
        view.state == PeersState::Ready && !view.peers.is_empty()
    })
    .await;
    assert_eq!(view.peers[0].status, PeerStatus::AwaitingApproval);
    let seen = rig.core.seen(&Method::POST, PEERS_PATH);
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].body,
        serde_json::to_string(&PeerScan {
            code: SecretString::new("wonton://peer?v=1&token=abc"),
        })
        .unwrap()
    );
}

/// 扫码失败：家里的服务器给的类别（`X-Wonton-Error`）落进 `Failed`。
#[tokio::test]
async fn a_failed_scan_fails_with_the_server_s_category() {
    for (kind, status, expected) in [
        ("code_revoked", 410, PeerError::CodeRevoked),
        ("too_many_requests", 429, PeerError::TooManyRequests),
        ("peer_rejected", 403, PeerError::PeerRejected),
        ("self_pairing", 400, PeerError::SelfPairing),
        ("already_paired", 409, PeerError::AlreadyPaired),
    ] {
        let rig = Rig::new().await;
        connected_and_listed(&rig, Vec::new()).await;
        rig.core
            .answer_headered(Method::POST, PEERS_PATH, peer_error_headered(status, kind));
        rig.app
            .dispatch(Action::Peers {
                action: wonton_protocol::PeerAction::ScanPeerCode {
                    code: SecretString::new("wonton://peer?v=1&token=abc"),
                },
            })
            .unwrap();
        assert!(
            matches!(
                &wait_failed(&rig, expected).await.state,
                PeersState::Failed { error, .. } if *error == expected
            ),
            "要落在 {expected:?}"
        );
    }
}

/// 比这个 App 新的核心给的类别落到 `Other`，不吞掉失败。
#[tokio::test]
async fn an_unknown_category_fails_with_other() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, Vec::new()).await;
    rig.core.answer_headered(
        Method::POST,
        PEERS_PATH,
        peer_error_headered(400, "code_lost"),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::ScanPeerCode {
                code: SecretString::new("wonton://peer?v=1&token=abc"),
            },
        })
        .unwrap();
    assert!(
        matches!(
            &wait_failed(&rig, PeerError::Other).await.state,
            PeersState::Failed {
                error: PeerError::Other,
                ..
            }
        ),
        "不认识的类别要落到 Other"
    );
}
