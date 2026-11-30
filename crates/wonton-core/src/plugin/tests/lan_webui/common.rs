//! 各行为子模块共用的夹具：能拼出网页/局域网端口清单的 compose 组装、假主机上的安装、发布的端口绑定。

use super::*;

pub(crate) const IDENTITY: &str = "sso: proxy, proxy: {headers: {Remote-User: '{user}'}}";
pub(crate) const OWN_LOGIN: &str = "sso: none";

/// `web` 是网页，环境变量写在 `env`；`lan.ports` 列网页的端口，`extra` 再加别的。
pub(crate) fn app(port: u16, webui: &str, env: &str, extra: &str) -> String {
    package(
        &format!(
            "  web:\n    image: nginx\n    environment: {{ADDRESSES: '${{WONTON_LAN_ADDRESSES}}', {env}}}\n  \
             smb:\n    image: example/samba"
        ),
        &format!(
            "  webui: {{service: web, port: {port}, {webui}}}\n  \
             lan:\n    ports: [{{service: web, port: {port}}}{extra}]\n  \
             permissions: [network.lan]"
        ),
    )
}

pub(crate) async fn web_port() -> u16 {
    serve(Router::new().route("/", get(|| async { "ok" })))
        .await
        .port()
}

pub(crate) fn parsed(compose: &str) -> PluginPackage {
    PluginPackage::parse(compose, &super::langs()).unwrap()
}

pub(crate) fn id() -> PluginId {
    PluginId::parse("app.test").unwrap()
}

pub(crate) fn published(docker: &FakeDocker, service: &str) -> Value {
    created(docker, service)["HostConfig"]["PortBindings"].clone()
}

pub(crate) fn ports_of(package: &PluginPackage) -> Vec<u16> {
    let ports = switched(package).map(|s| s.ports).unwrap_or_default();
    ports.iter().map(|p| p.port).collect()
}

pub(crate) fn with_client(port: u16, client: &str) -> String {
    app(port, OWN_LOGIN, "A: b", ", {service: smb, port: 445}").replace(
        "  permissions:",
        &format!(
            "    client: {client}\n  secrets:\n    pw: {{generate: {{bytes: 32}}}}\n  permissions:"
        ),
    )
}

pub(crate) const CLIENT: &str =
    "{address: 'http://{host}:4533', username: '{user}', password: '{secret:pw}'}";

pub(crate) fn status(m: &PluginManager) -> PluginStatus {
    m.list().into_iter().next().expect("装了插件").status
}
