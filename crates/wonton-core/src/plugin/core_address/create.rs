use std::collections::HashMap;

use bollard::models::{NetworkCreateRequest, NetworkInspect};
use ipnet::Ipv4Net;

use super::super::docker::{Engine, EngineError, GATEWAY_MODES, NetworkReach, from_bollard};
use crate::l10n;

impl Engine {
    /// 建插件网络，给核心留出最后一个可用地址。
    pub async fn create_network(
        &self,
        name: &str,
        labels: &HashMap<String, String>,
        reach: NetworkReach,
    ) -> Result<(), EngineError> {
        self.create_reserved(Self::reserved_request(name, labels, reach))
            .await
    }

    /// 按给定参数建一张网络，IPAM、内部与否、网关模式全由调用方写（入口的 `edge`、`relay` 是 compose
    /// 不管的死网络：没有服务引用它们，`compose up` 不会建）。
    pub async fn create_network_from(
        &self,
        request: NetworkCreateRequest,
    ) -> Result<(), EngineError> {
        self.create_raw(request).await
    }

    /// 同 [`Self::create_network`]，但在迁移预留的网段上建。
    pub(in crate::plugin) async fn create_network_at(
        &self,
        name: &str,
        labels: &HashMap<String, String>,
        reach: NetworkReach,
        subnet: Ipv4Net,
    ) -> Result<(), EngineError> {
        self.create_network_at_reserved(Self::reserved_request(name, labels, reach), subnet)
            .await
    }

    fn reserved_request(
        name: &str,
        labels: &HashMap<String, String>,
        reach: NetworkReach,
    ) -> NetworkCreateRequest {
        let isolated = GATEWAY_MODES.map(|mode| (mode.to_owned(), "isolated".to_owned()));
        NetworkCreateRequest {
            name: name.to_owned(),
            driver: Some("bridge".to_owned()),
            labels: Some(labels.clone()),
            internal: Some(reach != NetworkReach::Egress),
            options: (reach == NetworkReach::Isolated).then(|| isolated.into()),
            ..Default::default()
        }
    }

    pub(super) async fn create_raw(
        &self,
        request: NetworkCreateRequest,
    ) -> Result<(), EngineError> {
        let langs = self.owner_languages();
        let context = l10n::text(
            &langs,
            "plugin-install-coreaddr-context-create-network",
            &[("name", request.name.clone().into())],
        );
        self.docker
            .create_network(request)
            .await
            .map(|_| ())
            .map_err(|e| from_bollard(&langs, &context, e))
    }

    /// 查询网络；不存在时返回 `None`。
    pub async fn inspect_network(&self, name: &str) -> Result<Option<NetworkInspect>, EngineError> {
        let langs = self.owner_languages();
        let context = l10n::text(
            &langs,
            "plugin-install-coreaddr-context-inspect-network",
            &[("name", name.into())],
        );
        match self.docker.inspect_network(name, None).await {
            Ok(network) => Ok(Some(network)),
            Err(e) => match from_bollard(&langs, &context, e) {
                EngineError::NotFound(_) => Ok(None),
                other => Err(other),
            },
        }
    }
}
