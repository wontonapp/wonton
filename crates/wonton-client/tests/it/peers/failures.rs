//! 取列表失败按类别进状态，设置首页不放这一行。

use super::*;

/// 还没连上家里的服务器时取列表：按“连不上”失败，不是读不懂。
#[tokio::test]
async fn without_a_connection_the_list_fails_with_transport_unavailable() {
    let rig = Rig::new().await;
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RefreshPeers,
        })
        .unwrap();
    let view = wait_failed(&rig, PeerError::TransportUnavailable).await;
    assert!(matches!(&view.state, PeersState::Failed { message, .. } if !message.is_empty()));
    assert_eq!(peers_entry(&rig), None);
}

/// 隧道不通（本地代理回 502）：按“连不上”失败。
#[tokio::test]
async fn a_broken_tunnel_fails_with_transport_unavailable() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, Vec::new()).await;
    rig.core.answer_headered(
        Method::GET,
        PEERS_PATH,
        Headered(
            502,
            vec![(
                "x-wonton-tunnel-error".into(),
                "transport-unavailable".into(),
            )],
            "隧道未连接\n".into(),
        ),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RefreshPeers,
        })
        .unwrap();
    wait_failed(&rig, PeerError::TransportUnavailable).await;
    // 台数拿不到，设置首页不放这一行；刚才是 Ready，要等设置首页跟着撤掉。
    wait_peers_entry(&rig, None).await;
}

/// 读不懂的回应（不是 JSON）：按“读不懂”失败。
#[tokio::test]
async fn an_unreadable_response_fails_with_protocol() {
    let rig = Rig::new().await;
    rig.core
        .answer_always(Method::GET, PEERS_PATH, Canned(200, "不是 JSON".into()));
    rig.connected().await;
    wait_failed(&rig, PeerError::Protocol).await;
    assert_eq!(peers_entry(&rig), None);
}

/// 核心只让主人设备读配对接口：非主人的设备取不到列表，设置首页也没有这一行。
#[tokio::test]
async fn a_device_the_core_does_not_allow_sees_no_peers_entry() {
    let rig = Rig::new().await;
    rig.core.answer_always_headered(
        Method::GET,
        PEERS_PATH,
        peer_error_headered(401, "unauthenticated"),
    );
    rig.connected().await;
    wait_failed(&rig, PeerError::Unauthenticated).await;
    assert_eq!(peers_entry(&rig), None);
}
