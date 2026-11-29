//! 列表的行为测试：刷新取回已配对的服务器，设置首页的台数跟着列表走。

use super::*;

/// 刷新得到列表；设置首页的那一行跟着列表出现，台数是已配对的数量。
#[tokio::test]
async fn refreshing_lists_the_paired_servers_and_the_settings_entry() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, vec![row("abc12345.wonton"), row("def67890.wonton")]).await;
    let view = rig.app.peers();
    assert_eq!(view.peers.len(), 2);
    assert_eq!(view.code, None);
    wait_peers_entry(&rig, Some(SettingsEntry::Peers { count: 2 })).await;

    // 下拉刷新：列表换成最新的一份。
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![row("abc12345.wonton")]),
        ),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RefreshPeers,
        })
        .unwrap();
    wait_peers(&rig, |view| {
        view.state == PeersState::Ready && view.peers.len() == 1
    })
    .await;
    wait_peers_entry(&rig, Some(SettingsEntry::Peers { count: 1 })).await;
}
