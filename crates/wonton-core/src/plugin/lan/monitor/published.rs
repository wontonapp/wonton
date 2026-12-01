//! 核对容器实际发布的地址：开了局域网端口的容器都发布在同一组地址上时返回这组地址。

use std::collections::BTreeSet;
use std::net::IpAddr;

use super::super::{LanSpec, published};
use crate::plugin::manager::{InstallError, PluginManager};
use crate::plugin::manifest::PluginId;

fn lan_services(spec: &LanSpec) -> BTreeSet<&str> {
    spec.ports.iter().map(|p| p.service.as_str()).collect()
}

impl PluginManager {
    /// 开了局域网端口的容器都发布在同一组地址上时返回这组地址；有容器不在、或者各自发布的地址不一样时为 `None`。
    pub(super) async fn lan_published(
        &self,
        id: &PluginId,
        spec: &LanSpec,
    ) -> Result<Option<BTreeSet<IpAddr>>, InstallError> {
        let mut found: Option<BTreeSet<IpAddr>> = None;
        for service in lan_services(spec) {
            let name = self.cfg.instance.container(&id.slug(), service);
            let Some(host) = self
                .engine
                .inspect_container(&name)
                .await?
                .and_then(|c| c.host_config)
            else {
                return Ok(None);
            };
            let addresses = published(&host);
            if found.as_ref().is_some_and(|f| *f != addresses) {
                return Ok(None);
            }
            found = Some(addresses);
        }
        Ok(found)
    }
}
