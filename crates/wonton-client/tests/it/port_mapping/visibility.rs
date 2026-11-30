//! 插件页、widget 页和内容窗口在屏幕上时映射，离开就放掉。

use super::*;

/// 插件页在屏幕上就映射，看不见就放掉；自动映射不改主人手动打开的开关。
#[tokio::test]
async fn showing_a_plugin_page_maps_its_ports_and_leaving_releases_them() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    // 列表里再放一个带网页但没声明端口的插件；隧道层只认 PLUGIN（等于“这台服务器上没装”）。
    let mut other = wonton_client::InstalledPlugin {
        ..running("app.other")
    };
    other.web_url = Some("http://app.other.wonton.localhost/".to_owned());
    home.core
        .set_lists(vec![vec![remote(home.tcp, home.udp), other]]);

    app.show(Some(PLUGIN)).await;
    let mapping = app.mapping(PortMappingState::On).await;
    assert!(!mapping.enabled, "自动映射不动手动开关");
    assert_eq!(tcp_round_trip(home.tcp, b"visible").await, b"visible");

    // 屏幕上换成了别的插件：PLUGIN 的端口全放掉。
    app.show(Some("app.other")).await;
    app.mapping(PortMappingState::Off).await;
    std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp))).unwrap();
    let held = bind_udp_until_free(home.udp).await;
    assert!(!app.mapping(PortMappingState::Off).await.enabled);
    // 没声明端口的插件不多出条目。
    assert_eq!(app.core.plugins().port_mappings.len(), 1);
    drop(held);

    // 页面换回来，不用动开关又映射上。
    app.show(Some(PLUGIN)).await;
    app.mapping(PortMappingState::On).await;
    assert_eq!(tcp_round_trip(home.tcp, b"again").await, b"again");
}

/// widget 页（ADR-0096）在栈顶时也映射插件的端口：通话的媒体走这些端口；关掉页面就放掉。
#[tokio::test]
async fn showing_a_widget_page_maps_its_ports_and_closing_releases_them() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    let mut call = remote(home.tcp, home.udp);
    call.matrix_widget = Some(wonton_client::PluginWidget {
        url: "/room?widgetId=$matrix_widget_id".to_owned(),
        entry: wonton_client::WidgetEntry::VideoCall,
        capabilities: Vec::new(),
    });
    home.core.set_lists(vec![vec![call]]);
    // 列表不会自己重取（没有插件页开着就不轮询）：明说刷新一次。
    app.core
        .dispatch(wonton_client::Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins,
        })
        .unwrap();
    app.plugins(|view| {
        view.installed.as_ref().is_some_and(|list| {
            list.plugins
                .iter()
                .any(|plugin| plugin.matrix_widget.is_some())
        })
    })
    .await;

    // 没登录聊天，驱动起不来、页面停在出错上，但它在栈顶：映射看的是页面在不在，不是驱动。
    let widget = wonton_client::TabRef::Widget {
        plugin_id: PLUGIN.to_owned(),
        room_id: "!call:home.example".to_owned(),
    };
    let deadline = std::time::Instant::now() + WAIT;
    while let Err(error) = app.core.dispatch(wonton_client::Action::Pages {
        action: wonton_protocol::PageAction::OpenPage {
            tab: widget.clone(),
        },
    }) {
        // 页面那边可能还没收到新列表，同 `App::show`。
        assert!(
            std::time::Instant::now() < deadline,
            "打不开 widget 页：{error:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        app.core.pages().stack.last().map(|open| open.tab.clone()),
        Some(widget)
    );
    let mapping = app.mapping(PortMappingState::On).await;
    assert!(!mapping.enabled, "自动映射不动手动开关");
    assert_eq!(tcp_round_trip(home.tcp, b"call").await, b"call");

    app.core
        .dispatch(wonton_client::Action::Pages {
            action: wonton_protocol::PageAction::ClosePage,
        })
        .unwrap();
    app.mapping(PortMappingState::Off).await;
}

#[tokio::test]
async fn content_windows_keep_ports_until_the_last_page_closes() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.show(Some(PLUGIN)).await;
    let tab = wonton_client::TabRef::Plugin {
        plugin_id: PLUGIN.to_owned(),
        page: None,
    };
    let first = app.core.subscribe_content_page(tab.clone()).unwrap();
    let second = app.core.subscribe_content_page(tab).unwrap();
    app.show(None).await;
    app.mapping(PortMappingState::On).await;
    assert_eq!(
        tcp_round_trip(home.tcp, b"content only").await,
        b"content only"
    );
    first.cancel();
    assert_eq!(
        tcp_round_trip(home.tcp, b"second window").await,
        b"second window"
    );
    drop(second);
    app.mapping(PortMappingState::Off).await;
    std::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, home.tcp))).unwrap();
    let _udp = bind_udp_until_free(home.udp).await;
    assert!(app.core.pages().stack.is_empty());
}
