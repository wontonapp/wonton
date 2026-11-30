//! 手动开关的语义：不受页面不可见影响，进后台照常，关掉即放。

use super::*;

/// 手动打开的映射不被页面看不见关掉：再连一次，服务器拒绝的原因照样经还开着的监听报上来。
#[tokio::test]
async fn a_manually_opened_mapping_survives_the_page_becoming_invisible() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.map(true);
    app.mapping(PortMappingState::On).await;
    app.show(Some(PLUGIN)).await;
    app.show(None).await;

    home.refuse(Some(PortResolveError::PluginNotRunning));
    let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, home.tcp))
        .await
        .unwrap();
    tcp.write_all(b"x").await.unwrap();
    assert!(
        app.mapping(PortMappingState::PluginNotRunning)
            .await
            .enabled
    );
    home.refuse(None);
    assert!(
        std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp))).is_err()
    );
    assert_eq!(tcp_round_trip(home.tcp, b"still").await, b"still");
}

/// 页面开着时把开关关掉仍映射；开关只代表手动，页面看不见了才停。
#[tokio::test]
async fn turning_the_switch_off_while_the_page_is_visible_keeps_mapping() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.show(Some(PLUGIN)).await;
    app.mapping(PortMappingState::On).await;

    app.map(false);
    // 关掉开关后仍映射：再连一次，服务器拒绝的原因照样经还开着的监听报上来。
    home.refuse(Some(PortResolveError::PluginNotRunning));
    let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, home.tcp))
        .await
        .unwrap();
    tcp.write_all(b"x").await.unwrap();
    let mapping = app.mapping(PortMappingState::PluginNotRunning).await;
    assert!(!mapping.enabled, "页面可见时关开关只是去掉手动");
    home.refuse(None);
    assert_eq!(
        tcp_round_trip(home.tcp, b"still visible").await,
        b"still visible"
    );

    app.show(None).await;
    app.mapping(PortMappingState::Off).await;
    std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp))).unwrap();
    bind_udp_until_free(home.udp).await;
}

/// 手动映射是给第三方 App 用的，App 进后台照常。
#[tokio::test]
async fn a_manually_opened_mapping_stays_on_in_the_background() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.map(true);
    app.mapping(PortMappingState::On).await;

    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::AppBackgrounded,
        })
        .unwrap();
    // 拒绝同步：能等到拒绝原因，说明监听还在，后台那次核对也处理完了。
    home.refuse(Some(PortResolveError::PluginNotRunning));
    let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, home.tcp))
        .await
        .unwrap();
    tcp.write_all(b"x").await.unwrap();
    assert!(
        app.mapping(PortMappingState::PluginNotRunning)
            .await
            .enabled
    );
    home.refuse(None);
    assert!(
        std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp))).is_err()
    );

    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::AppForegrounded,
        })
        .unwrap();
    assert_eq!(tcp_round_trip(home.tcp, b"back").await, b"back");
    assert!(app.mapping(PortMappingState::On).await.enabled);
}
#[tokio::test]
async fn turning_mapping_off_frees_the_ports_and_the_switch_is_remembered() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = mapped(&home, dir.path()).await;
    drop(app);
    let app = App::open(dir.path());
    app.connect(&home);
    assert!(
        app.mapping(PortMappingState::On).await.enabled,
        "switch kept per server"
    );
    app.map(false);
    assert!(!app.mapping(PortMappingState::Off).await.enabled);
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp));
    std::net::TcpListener::bind(addr).unwrap();
    let _held = bind_udp_until_free(home.udp).await;
}
