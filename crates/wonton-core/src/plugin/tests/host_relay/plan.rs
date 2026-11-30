//! 渲染计划：宿主网络上的网页和 MCP 各配一个中继，插件网络上的服务不配。

use super::*;

#[test]
fn host_webui_and_mcp_get_relays_on_the_host_network() {
    let yaml = package(
        "  web:\n    image: nginx\n    network_mode: host\n    healthcheck: {test: ['CMD', 'true']}\n  \
         mcp:\n    image: nginx\n    network_mode: host\n",
        "  webui: {service: web, port: 8123, sso: none}\n  mcp: {service: mcp, port: 9000, transport: streamable-http}\n  \
         permissions: [network.host]",
    );
    let plan = super::super::render::dry_run(
        &PluginPackage::parse(&yaml, &super::langs()).unwrap(),
        &super::langs(),
    )
    .unwrap();
    let relays = &plan.relays;
    assert_eq!(relays.len(), 2);
    assert_eq!(relays[0].service, "web");
    assert_eq!(relays[0].port, 8123);
    assert_eq!(relays[1].service, "mcp");
    for relay in relays {
        let name = super::super::host_relay::container(&Default::default(), "app-test", relay);
        let container = plan.containers.iter().find(|c| c.name == name).unwrap();
        let host = container.body.host_config.as_ref().unwrap();
        assert_eq!(host.network_mode.as_deref(), Some("host"));
        let dir = crate::config::DEFAULT_RELAY_DIR;
        assert_eq!(host.binds.as_ref().unwrap()[0], format!("{dir}:{dir}"));
        let socket = socket_path(Path::new(dir), &Default::default(), "app-test", relay);
        assert_eq!(
            container.body.cmd.as_ref().unwrap()[0],
            format!(
                "UNIX-LISTEN:{},fork,mode=0660,unlink-early",
                socket.display()
            )
        );
    }
}

#[test]
fn services_in_the_plugin_network_get_no_relay() {
    let yaml = package(
        "  web:\n    image: nginx",
        "  webui: {service: web, port: 80, sso: none}\n  permissions: []",
    );
    let plan = super::super::render::dry_run(
        &PluginPackage::parse(&yaml, &super::langs()).unwrap(),
        &super::langs(),
    )
    .unwrap();
    assert!(plan.relays.is_empty());
}
