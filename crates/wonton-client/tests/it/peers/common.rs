//! “其他服务器”测试共用的夹具：假核心的回应、等待，以及设置首页的那一行。

use super::*;

/// 安静窗：要跨过完整的轮询周期（间隔是客户端核心里的 3 秒常量）。核心跑在自己的运行时里，
/// 测试的暂停时钟驱动不了它，只能观察真实时间（同 tabs/polling.rs 的 `QUIET`）。
pub(super) const QUIET: Duration = Duration::from_secs(8);
/// 已配对服务器的状态按探活周期（30 秒）取：等一个变化要跨过整整一个周期再加余量。
pub(super) const STATUS_WAIT: Duration = Duration::from_secs(45);

pub(super) fn peers_view(peers: Vec<PeerRow>) -> String {
    serde_json::to_string(&PeersView {
        peers,
        requests: Vec::new(),
        rejected: Vec::new(),
    })
    .unwrap()
}

pub(super) fn view_with(
    peers: Vec<PeerRow>,
    requests: Vec<PeerRequestRow>,
    rejected: Vec<RejectedPeerRow>,
) -> String {
    serde_json::to_string(&PeersView {
        peers,
        requests,
        rejected,
    })
    .unwrap()
}

pub(super) fn row(server_name: &str) -> PeerRow {
    PeerRow {
        server_name: server_name.to_owned(),
        owner_user_id: format!("@alex:{server_name}"),
        owner_display_name: "Alex".into(),
        status: PeerStatus::Connected,
        last_connected_ms: None,
        detail: None,
    }
}

pub(super) fn request(id: &str, server_name: &str) -> PeerRequestRow {
    PeerRequestRow {
        id: id.to_owned(),
        server_name: server_name.to_owned(),
        owner_user_id: format!("@sam:{server_name}"),
        owner_display_name: "Sam".into(),
        received_at_ms: 1_799_000_100_000,
        conflicts_with: None,
        detail: Some("endpoint 1a2b3c4d".into()),
    }
}

pub(super) fn rejected(id: &str, server_name: &str) -> RejectedPeerRow {
    RejectedPeerRow {
        id: id.to_owned(),
        server_name: server_name.to_owned(),
        owner_user_id: format!("@sam:{server_name}"),
        owner_display_name: "Sam".into(),
        rejected_at_ms: 1_799_000_200_000,
        detail: None,
    }
}

/// 家里的服务器的错误回应：类别在响应头和错误体里（说明按 App 的语言写好，这里用测试里的占位句）。
pub(super) fn peer_error_headered(status: u16, kind: &str) -> Headered {
    Headered(
        status,
        vec![(PEER_ERROR_HEADER.to_owned(), kind.to_owned())],
        serde_json::json!({"error": {"kind": kind, "message": "核心写的说明"}}).to_string(),
    )
}

pub(super) async fn wait_peers(
    rig: &Rig,
    done: impl FnMut(&PeersViewModel) -> bool,
) -> PeersViewModel {
    wait_peers_within(rig, WAIT, done).await
}

pub(super) async fn wait_peers_within(
    rig: &Rig,
    within: Duration,
    mut done: impl FnMut(&PeersViewModel) -> bool,
) -> PeersViewModel {
    // 订阅 ViewModel 本身，不按固定间隔去读：状态一变就被叫醒，也不会抢在会话先读到的旧值上。
    let subscription = rig.app.subscribe_peers();
    let mut latest = rig.app.peers();
    let wait = async {
        while let Some(view) = subscription.next().await {
            latest = view;
            if done(&latest) {
                return true;
            }
        }
        false
    };
    match tokio::time::timeout(within, wait).await {
        Ok(true) => latest,
        _ => panic!("{:?}", rig.app.peers()),
    }
}

pub(super) async fn wait_failed(rig: &Rig, error: PeerError) -> PeersViewModel {
    wait_peers(
        rig,
        |view| matches!(&view.state, PeersState::Failed { error: got, .. } if *got == error),
    )
    .await
}

/// 设置首页里的“其他服务器”一行；还没有时为空。
pub(super) fn peers_entry(rig: &Rig) -> Option<SettingsEntry> {
    rig.app
        .settings()
        .sections
        .iter()
        .flat_map(|section| section.entries.iter().cloned())
        .find(|entry| matches!(entry, SettingsEntry::Peers { .. }))
}

/// 等那一行变成期望的样子。设置首页是跟着 peers 的 watch 另算的，比页面状态晚一步，读完页面直接断言会抢跑。
pub(super) async fn wait_peers_entry(rig: &Rig, expected: Option<SettingsEntry>) {
    wait_peers_entry_within(rig, WAIT, expected).await;
}

pub(super) async fn wait_peers_entry_within(
    rig: &Rig,
    within: Duration,
    expected: Option<SettingsEntry>,
) {
    // 这一行是设置 ViewModel 里算出来的：订阅它，变了再比。
    let subscription = rig.app.subscribe_settings();
    let wait = async {
        while subscription.next().await.is_some() {
            if peers_entry(rig) == expected {
                return true;
            }
        }
        false
    };
    match tokio::time::timeout(within, wait).await {
        Ok(true) => {}
        _ => panic!("设置首页的“其他服务器”一行没有变成 {expected:?}"),
    }
}

/// 连上后自动取一次列表（设置首页的台数要它），等它落地。
pub(super) async fn connected_and_listed(rig: &Rig, peers: Vec<PeerRow>) {
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(StatusCode::OK.as_u16(), peers_view(peers)),
    );
    rig.connected().await;
    wait_peers(rig, |view| view.state == PeersState::Ready).await;
}
