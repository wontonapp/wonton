//! 防火墙提示：只监听回环且探测得到时不提示，监听通配地址、地址不明或探测不到时提示。

use super::super::manager::{manager_in_container, manager_with};
use super::common::*;
use super::*;

#[tokio::test]
async fn a_loopback_only_host_webui_gets_no_firewall_notice() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_in_container(engine, &dir);
    let socket = socket_of(&m, Purpose::Webui);
    serve(&socket);
    let port = free_port();
    docker.on_exec_output(move |container, argv, _| {
        assert_eq!(container, "wonton-app-test--relay-webui");
        assert_eq!(argv, ["cat", "/proc/net/tcp", "/proc/net/tcp6"]);
        (
            0,
            format!(
                "{}{}{}",
                proc_header(),
                proc_line("0100007F", port, "0A"),
                proc_line("00000000000000000000000001000000", port, "0A")
            ),
            String::new(),
        )
    });
    m.install(
        &host_webui(port),
        &[Permission::NetworkHost],
        super::langs(),
    )
    .await
    .unwrap();
    let id = PluginId::parse("app.test").unwrap();
    let detail = m.installed_detail(&id, &Languages::default()).unwrap();
    assert!(detail.notices.is_empty(), "{:?}", detail.notices);
}

#[tokio::test]
async fn a_wildcard_host_webui_still_gets_the_firewall_notice() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_in_container(engine, &dir);
    let socket = socket_of(&m, Purpose::Webui);
    serve(&socket);
    let port = free_port();
    docker.on_exec_output(move |_, _, _| {
        (
            0,
            format!("{}{}", proc_header(), proc_line("00000000", port, "0A")),
            String::new(),
        )
    });
    m.install(
        &host_webui(port),
        &[Permission::NetworkHost],
        super::langs(),
    )
    .await
    .unwrap();
    let id = PluginId::parse("app.test").unwrap();
    let detail = m.installed_detail(&id, &Languages::default()).unwrap();
    let notices: Vec<&str> = detail.notices.iter().map(|n| n.text.as_str()).collect();
    let expected = crate::l10n::text(&Languages::default(), "plugin-firewall-notice", &[]);
    assert!(notices.contains(&expected.as_str()), "{notices:?}");
}

#[tokio::test]
async fn an_unknown_listener_does_not_claim_a_firewall() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_in_container(engine, &dir);
    let socket = socket_of(&m, Purpose::Webui);
    serve(&socket);
    docker.on_exec_output(move |_, _, _| (0, proc_header(), String::new()));
    m.install(
        &host_webui(free_port()),
        &[Permission::NetworkHost],
        super::langs(),
    )
    .await
    .unwrap();
    let id = PluginId::parse("app.test").unwrap();
    let detail = m.installed_detail(&id, &Languages::default()).unwrap();
    assert!(detail.notices.is_empty(), "{:?}", detail.notices);
}

#[tokio::test]
async fn a_reachable_host_webui_gets_no_firewall_notice() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let socket = socket_of(&m, Purpose::Webui);
    serve(&socket);
    // 直连探测打的是 127.0.0.1 上的这个端口：真的有人监听，不该提示防火墙。
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        axum::serve(listener, axum::Router::new().fallback(|| async { "ok" }))
            .await
            .unwrap();
    });
    m.install(
        &host_webui(port),
        &[Permission::NetworkHost],
        super::langs(),
    )
    .await
    .unwrap();
    let id = PluginId::parse("app.test").unwrap();
    let detail = m.installed_detail(&id, &Languages::default()).unwrap();
    assert!(detail.notices.is_empty(), "{:?}", detail.notices);
}

#[tokio::test]
async fn an_unreadable_network_does_not_claim_a_firewall() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_in_container(engine, &dir);
    let package = PluginPackage::parse(&host_webui(39871), &super::langs()).unwrap();
    assert_eq!(
        m.direct_webui_probe(&package.manifest, "wonton-missing")
            .await,
        None
    );
}
