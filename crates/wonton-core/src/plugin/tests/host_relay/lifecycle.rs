//! 安装、看守和卸载宿主网络的中继：装的时候经中继探通并报防火墙，中继缺了看守补回来，卸载一起带走。

use super::super::manager::manager_with;
use super::common::*;
use super::*;

#[tokio::test]
async fn installing_a_host_webui_goes_through_the_relay_and_reports_the_firewall() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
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
async fn a_host_mcp_service_is_reached_through_its_socket() {
    let yaml = package(
        "  mcp:\n    image: nginx\n    network_mode: host",
        "  mcp: {service: mcp, port: 9000, transport: streamable-http}\n  permissions: [network.host]",
    );
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    m.install(&yaml, &[Permission::NetworkHost], super::langs())
        .await
        .unwrap();

    let servers = m.mcp_servers();
    let [server] = &servers[..] else {
        panic!("{servers:?}")
    };
    assert_eq!(
        server.socket.as_deref(),
        Some(socket_of(&m, Purpose::Mcp).as_path())
    );
    assert_eq!(server.url, "http://localhost/mcp");
}

#[tokio::test]
async fn the_watch_brings_a_missing_relay_back() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let socket = socket_of(&m, Purpose::Webui);
    serve(&socket);
    let port = free_port();
    m.install(
        &host_webui(port),
        &[Permission::NetworkHost],
        super::langs(),
    )
    .await
    .unwrap();
    let relay = super::super::names::container_name("app-test", "relay-webui");
    assert!(docker.containers().contains(&relay));
    m.engine.remove_container(&relay).await.unwrap();
    assert!(!docker.containers().contains(&relay));
    m.watch_containers().await;
    assert!(docker.containers().contains(&relay));
}

#[tokio::test]
async fn uninstalling_takes_the_relay_with_it() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let socket = socket_of(&m, Purpose::Webui);
    serve(&socket);
    let port = free_port();
    m.install(
        &host_webui(port),
        &[Permission::NetworkHost],
        super::langs(),
    )
    .await
    .unwrap();
    let relay = super::super::names::container_name("app-test", "relay-webui");
    assert!(docker.containers().contains(&relay));
    m.uninstall(
        &PluginId::parse("app.test").unwrap(),
        false,
        &super::langs(),
    )
    .await
    .unwrap();
    assert!(!docker.containers().contains(&relay));
}
