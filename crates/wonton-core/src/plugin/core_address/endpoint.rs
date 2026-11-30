use bollard::models::{EndpointIpamConfig, EndpointSettings, NetworkConnectRequest};

use super::super::docker::{Engine, EngineError, from_bollard};
use crate::l10n;

/// 容器在网络里的端点。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Endpoint {
    /// 指定的 IPv4 地址；为空时由 Docker 分配。
    pub address: Option<String>,
    pub aliases: Vec<String>,
    pub gw_priority: Option<i64>,
}

impl Engine {
    /// 容器在网络里的端点，容器停着也有；容器不在或者没接这个网络时为空。
    pub async fn endpoint(
        &self,
        container: &str,
        network: &str,
    ) -> Result<Option<EndpointSettings>, EngineError> {
        let info = self.inspect_container(container).await?;
        Ok(info
            .and_then(|info| info.network_settings)
            .and_then(|settings| settings.networks)
            .and_then(|mut networks| networks.remove(network)))
    }

    /// 容器在网络里的 IPv4 地址；容器不在、没接这个网络或者停着时为空。
    pub async fn endpoint_address(
        &self,
        container: &str,
        network: &str,
    ) -> Result<Option<String>, EngineError> {
        let endpoint = self.endpoint(container, network).await?;
        Ok(endpoint
            .and_then(|endpoint| endpoint.ip_address)
            .filter(|ip| !ip.is_empty()))
    }

    /// 以指定的地址、别名和网关优先级接入网络。优先级的道理见 [`Engine::connect_network`]。
    pub async fn connect_network_at(
        &self,
        network: &str,
        container: &str,
        endpoint: Endpoint,
    ) -> Result<(), EngineError> {
        let request = NetworkConnectRequest {
            container: container.to_owned(),
            endpoint_config: Some(EndpointSettings {
                aliases: Some(endpoint.aliases),
                gw_priority: endpoint.gw_priority,
                ipam_config: endpoint.address.map(|address| EndpointIpamConfig {
                    ipv4_address: Some(address),
                    ..Default::default()
                }),
                ..Default::default()
            }),
        };
        self.docker
            .connect_network(network, request)
            .await
            .map_err(|e| {
                let langs = self.owner_languages();
                from_bollard(
                    &langs,
                    &l10n::text(
                        &langs,
                        "plugin-install-docker-context-connect-network",
                        &[("container", container.into()), ("network", network.into())],
                    ),
                    e,
                )
            })
    }
}
