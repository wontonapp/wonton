//! 删除的行为测试：删掉后刷新，删掉最后一台时台数归零。

use super::*;

/// 删除成功后列表刷新：那一条没了，设置首页的台数跟着变。
#[tokio::test]
async fn removing_a_peer_refreshes_the_list() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, vec![row("abc12345.wonton"), row("def67890.wonton")]).await;

    rig.core.answer(
        Method::DELETE,
        &peer_path("abc12345.wonton"),
        Canned(StatusCode::OK.as_u16(), "{}".into()),
    );
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![row("def67890.wonton")]),
        ),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RemovePeer {
                server_name: "abc12345.wonton".into(),
            },
        })
        .unwrap();
    wait_peers(&rig, |view| {
        view.state == PeersState::Ready && view.peers.len() == 1
    })
    .await;
    wait_peers_entry(&rig, Some(SettingsEntry::Peers { count: 1 })).await;
}

/// 删掉最后一台：列表空掉，设置首页的“其他服务器”是 0，不是删掉之前那 1。
#[tokio::test]
async fn removing_the_last_peer_zeroes_the_settings_count() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, vec![row("abc12345.wonton")]).await;
    wait_peers_entry(&rig, Some(SettingsEntry::Peers { count: 1 })).await;

    rig.core.answer(
        Method::DELETE,
        &peer_path("abc12345.wonton"),
        Canned(StatusCode::OK.as_u16(), "{}".into()),
    );
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(StatusCode::OK.as_u16(), peers_view(Vec::new())),
    );
    // 取列表压住：那一行要在删除成功后马上没有，不等下一次取列表。
    rig.core.hold(Method::GET, PEERS_PATH);
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RemovePeer {
                server_name: "abc12345.wonton".into(),
            },
        })
        .unwrap();
    wait_peers(&rig, |view| view.peers.is_empty()).await;
    rig.core.release(Method::GET, PEERS_PATH);
    wait_peers(&rig, |view| view.state == PeersState::Ready).await;
    wait_peers_entry(&rig, Some(SettingsEntry::Peers { count: 0 })).await;
}
