//! 清单必须同时声明端口和权限；示例合法。

use super::*;

#[test]
fn manifests_must_declare_ports_and_permission_together() {
    let parse = |extra: &str| {
        let compose = package("  samba:\n    image: example/samba", extra);
        PluginPackage::parse(&compose, &super::langs())
            .map(|p| dry_run(&p, &super::langs()).map(|_| ()))
    };
    let invalid = |extra: &str| match parse(extra) {
        Err(PackageError::Manifest(e)) => e.to_string(),
        other => panic!("{extra} 应不合法：{other:?}"),
    };
    let port = "  lan: {ports: [{service: samba, port: 445}]}\n";
    assert!(invalid(&format!("{port}  permissions: []")).contains("network.lan"));
    assert!(invalid("  permissions: [network.lan]").contains("lan.ports"));
    let bot = format!("{port}  bot: {{}}\n  permissions: [network.lan, matrix.bot]");
    assert!(invalid(&bot).contains("matrix.bot"));
    let twice = "  lan: {ports: [{service: samba, port: 445}, {service: samba, port: 445}]}\n  \
                 permissions: [network.lan]";
    assert!(invalid(twice).contains(&super::message(
        "plugin-settings-lan-port-duplicate",
        &[("port", "445/tcp")],
    )));
    let zero = "  lan: {ports: [{service: samba, port: 0}]}\n  permissions: [network.lan]";
    assert!(invalid(zero).contains("0"));
    let web = "  mcp: {service: samba, port: 80, transport: streamable-http}\n  lan: {ports: [{service: samba, port: 80}]}\n  \
               permissions: [network.lan]";
    assert!(invalid(web).contains("mcp"));
    // 同一个端口号的 UDP 不是 MCP。
    let udp = web.replace("port: 80}]", "port: 80, protocol: udp}]");
    assert!(matches!(parse(&udp), Ok(Ok(()))));
    // 网页的端口可以列，默认不开（`lan_webui`）。
    let webui = "  webui: {service: samba, port: 80}\n  lan: {ports: [{service: samba, port: 80}]}\n  \
                 permissions: [network.lan]";
    assert!(matches!(parse(webui), Ok(Ok(()))));
    let unknown = "  lan: {ports: [{service: nas, port: 445}]}\n  permissions: [network.lan]";
    assert!(matches!(
        parse(unknown),
        Err(PackageError::UnknownService { .. })
    ));
    let isolated = package(
        "  samba:\n    image: example/samba\n    network_mode: none",
        &format!("{port}  permissions: [network.lan]"),
    );
    let pkg = PluginPackage::parse(&isolated, &super::langs()).unwrap();
    let err = dry_run(&pkg, &super::langs()).unwrap_err().to_string();
    assert!(err.contains("network_mode: none"), "{err}");
}

#[test]
fn the_example_is_valid() {
    let pkg = PluginPackage::parse(include_str!("../examples/lan.yaml"), &super::langs()).unwrap();
    let ports = &pkg.manifest.lan.as_ref().expect("有 lan").ports;
    assert_eq!(ports[0].key(), "445/tcp");
    dry_run(&pkg, &super::langs()).unwrap();
}
