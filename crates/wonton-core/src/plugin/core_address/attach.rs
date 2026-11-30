use std::net::Ipv4Addr;

use super::super::docker::{Engine, EngineError};
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Manifest, Sso};
use super::address::{last_usable, layout_of, no_layout};
use super::endpoint::Endpoint;
use crate::l10n;

impl Engine {
    /// 插件网络里留给核心的地址。网络还没留出来（核心升级前建的）时报错：这时指定地址接入，Engine 28 会拒绝。
    pub async fn core_address(&self, network: &str) -> Result<Ipv4Addr, EngineError> {
        let langs = self.owner_languages();
        let context = l10n::text(
            &langs,
            "plugin-install-coreaddr-context-inspect-network",
            &[("name", network.into())],
        );
        let found = self
            .inspect_network(network)
            .await?
            .ok_or_else(|| EngineError::NotFound(context.clone()))?;
        let layout = layout_of(&found).ok_or_else(|| no_layout(&langs, &context))?;
        if !layout.reserved {
            return Err(EngineError::Rejected {
                context,
                message: l10n::text(&langs, "plugin-install-coreaddr-no-core-address", &[]),
            });
        }
        last_usable(layout.subnet).ok_or_else(|| no_layout(&langs, &context))
    }
}

impl PluginManager {
    /// 把核心接到网络里留给它的地址上；已经接着但地址不对时断开重接。
    pub(in crate::plugin) async fn attach_core(
        &self,
        network: &str,
        core: &str,
        manifest: &Manifest,
    ) -> Result<(), InstallError> {
        self.attach_mailpit(network, manifest).await?;
        let address = self.engine.core_address(network).await?.to_string();
        let current = self.engine.endpoint_address(core, network).await?;
        if current.as_deref() == Some(address.as_str())
            && !super::super::bot_web_registry::has_bot_web(manifest)
        {
            return Ok(());
        }
        let aliases = self.runtime_core_aliases(manifest)?;
        let actual_aliases = self
            .engine
            .inspect_container(core)
            .await?
            .and_then(|info| info.network_settings)
            .and_then(|settings| settings.networks)
            .and_then(|mut networks| networks.remove(network))
            .and_then(|endpoint| endpoint.aliases)
            .unwrap_or_default();
        if current.as_deref() == Some(address.as_str())
            && aliases.iter().all(|alias| actual_aliases.contains(alias))
        {
            return Ok(());
        }
        if current.is_some() {
            self.engine.disconnect_network(network, core).await?;
        }
        let endpoint = Endpoint {
            address: Some(address),
            aliases: self.core_aliases_of(manifest),
            gw_priority: Some(-1),
        };
        self.engine
            .connect_network_at(network, core, endpoint)
            .await?;
        Ok(())
    }

    /// 声明了 `webui.sso: proxy` 时注入的 `WONTON_CORE_ADDRESS`。核心直接跑在宿主上（开发时）时是网桥的网关，这条
    /// 不起作用，只用于开发。
    pub(in crate::plugin) async fn core_address_var(
        &self,
        manifest: &Manifest,
        network: &str,
    ) -> Result<Option<String>, InstallError> {
        if manifest.webui.as_ref().is_none_or(|w| w.sso != Sso::Proxy) {
            return Ok(None);
        }
        let address = match &self.cfg.core_container {
            Some(_) => self.engine.core_address(network).await?.to_string(),
            None => self.engine.network_gateway(network).await?,
        };
        Ok(Some(address))
    }
}
