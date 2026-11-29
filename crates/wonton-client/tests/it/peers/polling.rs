//! 轮询的行为测试：有可等的东西才取列表，没人可等就停。

use super::*;

/// 出码页开着：几秒取一次列表，对方扫了以后请求马上出现；关掉出码页、也没有可等的东西就停。
#[tokio::test]
async fn an_open_code_page_polls_fast_and_hiding_it_stops() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, Vec::new()).await;

    let code = PeerCode {
        code: SecretString::new("wonton://peer?v=1&token=abc"),
    };
    rig.core.answer(
        Method::GET,
        &peer_code_path(),
        Canned(
            StatusCode::OK.as_u16(),
            serde_json::to_string(&code).unwrap(),
        ),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::ShowPeerCode,
        })
        .unwrap();
    wait_peers(&rig, |view| view.code.is_some()).await;

    // 对方扫了：下一次快取把请求带进来。
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            view_with(
                Vec::new(),
                vec![request("r1", "abc12345.wonton")],
                Vec::new(),
            ),
        ),
    );
    wait_peers_within(&rig, QUIET, |view| !view.requests.is_empty()).await;

    // 关掉出码页，把请求也处理掉：没有可等的东西就不再取。
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(StatusCode::OK.as_u16(), peers_view(Vec::new())),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RefreshPeers,
        })
        .unwrap();
    wait_peers(&rig, |view| {
        view.state == PeersState::Ready && view.requests.is_empty() && view.code.is_some()
    })
    .await;
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::HidePeerCode,
        })
        .unwrap();
    wait_peers(&rig, |view| view.code.is_none()).await;
    let before = rig.core.seen(&Method::GET, PEERS_PATH).len();
    let deadline = Instant::now() + QUIET;
    while Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        rig.core.seen(&Method::GET, PEERS_PATH).len(),
        before,
        "没人可等了还在发列表请求"
    );
}

/// 扫码后对方点了同意：假核心把那条改成已连上，几秒内 ViewModel 跟上，不用退出页面再进。
#[tokio::test]
async fn an_approval_is_picked_up_by_the_poll() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, Vec::new()).await;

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
            action: wonton_protocol::PeerAction::ScanPeerCode {
                code: SecretString::new("wonton://peer?v=1&token=abc"),
            },
        })
        .unwrap();
    wait_peers(&rig, |view| {
        view.state == PeersState::Ready
            && view
                .peers
                .first()
                .is_some_and(|row| row.status == PeerStatus::AwaitingApproval)
    })
    .await;

    // 对方点了同意：下一次轮询取到改过的那行。
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![row("abc12345.wonton")]),
        ),
    );
    let view = wait_peers(&rig, |view| {
        view.state == PeersState::Ready
            && view
                .peers
                .first()
                .is_some_and(|row| row.status == PeerStatus::Connected)
    })
    .await;
    assert_eq!(view.peers.len(), 1);
}

/// 刚配对的一行先是「正在确认」（Checking）：假核心把它改成真状态后几秒内 ViewModel 跟上，
/// 之后没人可等，轮询停。
#[tokio::test]
async fn a_checking_row_is_followed_until_it_settles_and_polling_then_stops() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, Vec::new()).await;

    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![PeerRow {
                status: PeerStatus::Checking,
                ..row("abc12345.wonton")
            }]),
        ),
    );
    rig.app
        .dispatch(Action::Peers {
            action: wonton_protocol::PeerAction::RefreshPeers,
        })
        .unwrap();
    wait_peers(&rig, |view| {
        view.state == PeersState::Ready
            && view
                .peers
                .first()
                .is_some_and(|row| row.status == PeerStatus::Checking)
    })
    .await;

    // 第一次探活出了结果：下一次轮询取到改过的那行。
    rig.core.answer_always(
        Method::GET,
        PEERS_PATH,
        Canned(
            StatusCode::OK.as_u16(),
            peers_view(vec![row("abc12345.wonton")]),
        ),
    );
    let view = wait_peers(&rig, |view| {
        view.state == PeersState::Ready
            && view
                .peers
                .first()
                .is_some_and(|row| row.status == PeerStatus::Connected)
    })
    .await;
    assert_eq!(view.peers.len(), 1);

    // 变成真状态就没人可等：跨过完整的轮询周期再没有一个列表请求。
    let before = rig.core.seen(&Method::GET, PEERS_PATH).len();
    let deadline = Instant::now() + QUIET;
    while Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        rig.core.seen(&Method::GET, PEERS_PATH).len(),
        before,
        "没人可等了还在发列表请求"
    );
}

/// 没有可等的东西（码没有、列表里没有还没批的请求）时不发轮询请求。
#[tokio::test]
async fn with_nothing_to_wait_for_no_poll_requests_are_made() {
    let rig = Rig::new().await;
    connected_and_listed(&rig, vec![row("abc12345.wonton")]).await;

    let before = rig.core.seen(&Method::GET, PEERS_PATH).len();
    let deadline = Instant::now() + QUIET;
    while Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        rig.core.seen(&Method::GET, PEERS_PATH).len(),
        before,
        "没有可等的东西还在发列表请求"
    );
}
