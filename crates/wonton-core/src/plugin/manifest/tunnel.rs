use std::collections::BTreeMap;

use super::*;
use wonton_protocol::PortProtocol;

pub(super) fn validate_tunnel(manifest: &Manifest) -> Result<(), ManifestError> {
    let Some(tunnel) = &manifest.tunnel else {
        return Ok(());
    };
    let mcp = manifest.mcp.as_ref().map(|m| (&m.service, m.port));
    let mut seen = BTreeMap::new();
    for port in &tunnel.ports {
        if port.port < 1024 {
            return Err(ManifestError::Invalid(
                "tunnel.ports requires port >= 1024".to_owned(),
            ));
        }
        // 请求头和同号本机监听都不带 service，一个插件的端口/协议只能指向一个服务。
        if let Some(service) = seen.insert((port.port, port.protocol), &port.service) {
            return Err(ManifestError::Invalid(format!(
                "duplicate tunnel.ports endpoint {}: services {service} and {}",
                port.key(),
                port.service
            )));
        }
        // MCP is TCP; a UDP listener with the same number is a separate endpoint, as in lan.ports.
        if port.protocol == PortProtocol::Tcp && mcp == Some((&port.service, port.port)) {
            return Err(ManifestError::Invalid(
                "tunnel.ports cannot expose the MCP endpoint".to_owned(),
            ));
        }
    }
    Ok(())
}
