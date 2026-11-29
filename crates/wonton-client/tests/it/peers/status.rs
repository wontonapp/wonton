//! 已配对服务器的状态变化在一个探活周期左右显示出来，不用退出页面再进。

use super::*;

/// 页面开着、没有别的东西可等：对方掉线在一个探活周期左右显示出来，不用退出页面再进；
/// 对方随后删了这台（列表里没有了），设置首页的台数跟着变。
#[tokio::test]
async fn a_status_change_shows_up_within_a_probe_cycle() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, vec![row("abc12345.wonton")]).await;
    wait_peers_entry(&rig, Some(SettingsEntry::Peers { count: 1 })).await;

    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![PeerRow {
                status: PeerStatus::Offline,
                ..row("abc12345.wonton")
            }]),
        ),
    );
    let view = wait_peers_within(&rig, STATUS_WAIT, |view| {
        view.state == PeersState::Ready
            && view
                .peers
                .first()
                .is_some_and(|row| row.status == PeerStatus::Offline)
    })
    .await;
    assert_eq!(view.peers.len(), 1);

    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(StatusCode::OK.as_u16(), peers_view(Vec::new())),
    );
    wait_peers_within(&rig, STATUS_WAIT, |view| {
        view.state == PeersState::Ready && view.peers.is_empty()
    })
    .await;
    wait_peers_entry_within(&rig, STATUS_WAIT, Some(SettingsEntry::Peers { count: 0 })).await;
}
