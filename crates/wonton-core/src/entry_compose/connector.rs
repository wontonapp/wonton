//! 连接器配置。

use std::path::Path;

use anyhow::Context;
use serde_json::json;

use super::CONNECTOR_CONFIG;
use super::model::Config;

/// 连接器配置：有家名服务写 frpc 和它校验 frps 用的 CA，否则写路由器转发的 HAProxy 配置。
pub(super) fn write_connector(dir: &Path, config: &Config) -> anyhow::Result<()> {
    let directory = dir.join("entry");
    let Some(home) = config.registration else {
        crate::install::write_private(&directory.join("connector.cfg"), CONNECTOR_CONFIG)?;
        return Ok(());
    };
    let trusted_ca = config
        .relay_ca
        .context("中继连接必须配置 WONTON_FRP_CA_FILE（校验 frps 证书）")?;
    let ca = std::fs::read_to_string(trusted_ca)?;
    crate::install::write_private(&directory.join("relay-ca.pem"), &ca)?;
    let frpc = json!({
        "serverAddr":home.relay.host,"serverPort":home.relay.port,"user":home.home,
        "metadatas":{"token":home.frp_token},"loginFailExit":true,
        "transport":{"tls":{"enable":true,"disableCustomTLSFirstByte":false,"serverName":home.relay.server_name,"trustedCaFile":"/config/relay-ca.pem"},"heartbeatInterval":30,"heartbeatTimeout":90},
        "proxies":[{"name":"matrix","type":"https","localIP":"entry-edge.wonton.internal","localPort":8443,"customDomains":[home.domain],"transport":{"proxyProtocolVersion":"v2"}}]
    });
    crate::install::write_private(
        &directory.join("frpc.json"),
        &serde_json::to_string_pretty(&frpc)?,
    )
}
