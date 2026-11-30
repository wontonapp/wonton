//! 服务名保留：`relay-webui`、`relay-mcp` 不能拿来做服务名，带这两个前缀的名字可以。

use super::common::HOST_WEBUI;
use super::*;

#[test]
fn reserved_relay_service_names_are_rejected() {
    for host in [true, false] {
        for name in ["relay-webui", "relay-mcp"] {
            let services = format!("{HOST_WEBUI}  {name}:\n    image: nginx\n");
            let yaml = package(
                &services,
                "  webui: {service: web, port: 8123, sso: none}\n  \
                 mcp: {service: web, port: 9000, transport: streamable-http}\n  \
                 permissions: [network.host]",
            );
            let yaml = if host {
                yaml
            } else {
                yaml.replace("    network_mode: host\n", "")
                    .replace("[network.host]", "[]")
            };
            let error = PluginPackage::parse(&yaml, &super::langs()).unwrap_err();
            assert!(
                matches!(&error, PackageError::Service { service, .. } if service == name),
                "{name}, host={host}: {error}"
            );
        }
    }
}

#[test]
fn relay_service_name_prefixes_are_not_reserved() {
    let yaml = package(
        &format!(
            "{HOST_WEBUI}  relay-webui-custom:\n    image: nginx\n  \
             relay-mcp-custom:\n    image: nginx\n"
        ),
        "  webui: {service: web, port: 8123, sso: none}\n  \
         mcp: {service: web, port: 9000, transport: streamable-http}\n  \
         permissions: [network.host]",
    );
    let plan = super::super::render::dry_run(
        &PluginPackage::parse(&yaml, &super::langs()).unwrap(),
        &super::langs(),
    )
    .unwrap();
    let names: std::collections::BTreeSet<_> = plan.containers.iter().map(|c| &c.name).collect();
    assert_eq!(names.len(), plan.containers.len());
}
