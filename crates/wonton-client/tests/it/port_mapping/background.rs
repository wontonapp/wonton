//! App 进后台算不可见，回前台恢复，不吃过期的页面。

use super::*;

/// App 进后台一律算不可见，回前台恢复，壳不用重报。
#[tokio::test]
async fn going_to_the_background_counts_as_invisible_and_foreground_restores_the_page() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.show(Some(PLUGIN)).await;
    app.mapping(PortMappingState::On).await;

    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::AppBackgrounded,
        })
        .unwrap();
    app.mapping(PortMappingState::Off).await;
    std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp))).unwrap();
    let held = bind_udp_until_free(home.udp).await;
    drop(held);

    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::AppForegrounded,
        })
        .unwrap();
    app.mapping(PortMappingState::On).await;
    assert_eq!(tcp_round_trip(home.tcp, b"back").await, b"back");
}

/// 后台期间页面被换走：回前台不吃旧的可见性。
#[tokio::test]
async fn a_page_left_while_backgrounded_stays_invisible_on_foreground() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.show(Some(PLUGIN)).await;
    app.mapping(PortMappingState::On).await;

    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::AppBackgrounded,
        })
        .unwrap();
    app.mapping(PortMappingState::Off).await;
    app.show(None).await;
    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::AppForegrounded,
        })
        .unwrap();
    assert_eq!(
        app.core.plugins().port_mappings[0].state,
        PortMappingState::Off
    );
    app.show(Some(PLUGIN)).await;
    app.mapping(PortMappingState::On).await;
}
