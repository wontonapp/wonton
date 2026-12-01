use super::super::super::PluginId;
use super::super::package;

pub(crate) fn id(value: &str) -> PluginId {
    PluginId::parse(value).unwrap()
}

pub(crate) fn consumer(declaration: &str, capability: &str) -> String {
    let variable = super::super::super::capabilities::var_url(capability);
    package(
        &format!("  web:\n    image: nginx\n    environment:\n      URL: ${{{variable}}}"),
        &format!("  permissions: []\n  {declaration}: [{capability}]"),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
}

pub(crate) fn provider(plugin: &str, capability: &str, credentials: &str) -> String {
    package(
        "  api:\n    image: nginx",
        &format!(
            "  permissions: []\n  provides:\n    {capability}:\n      service: api\n      port: 8080\n{credentials}"
        ),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
    .replace("id: app.test", &format!("id: {plugin}"))
}

pub(crate) fn high_privilege_provider(plugin: &str) -> String {
    provider(plugin, "x-acme.agent", "")
        .replace("  permissions: []", "  permissions: [docker.socket]")
        .replace(
            "    image: nginx",
            "    image: nginx\n    volumes: ['/var/run/docker.sock:/var/run/docker.sock']",
        )
}

/// 既提供也使用同一个能力的插件（ADR-0061 第 9 节）。
pub(crate) fn self_providing_plugin(plugin: &str, declaration: &str) -> String {
    package(
        "  api:\n    image: nginx\n    environment:\n      URL: ${WONTON_X_ACME_RELAY_URL}",
        &format!(
            "  permissions: []\n  {declaration}: [x-acme.relay]\n  provides:\n    x-acme.relay:\n      service: api\n      port: 8080"
        ),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
    .replace("id: app.test", &format!("id: {plugin}"))
}

/// 连接记录里没有使用方连到自己的。
pub(crate) fn no_self_connections(dir: &std::path::Path) -> bool {
    let bytes = std::fs::read(dir.join("plugins/capabilities/connections.json")).unwrap();
    let state: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    state["connections"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["consumer"] != c["provider"])
}
