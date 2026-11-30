//! 入口现在开不了时要回给 App 的阻断原因。

use super::checks::certificate_ready;
use super::{ApplyError, error, keyed};
use crate::gateway::Gateway;
use crate::plugin::clients_entry::SetupCheck;
use crate::plugin::manager::ClientPlugin;
use wonton_protocol::{ClientAuthKind, ClientsFailure, EntryBlock};

pub(crate) async fn block_reason(
    gateway: &Gateway,
    client: &ClientPlugin,
) -> Result<Option<EntryBlock>, ApplyError> {
    let entries = client.record.clients_entries;
    let credentials_pending = matches!(client.auth, ClientAuthKind::Credentials)
        && !gateway.plugins.credentials_ready(&client.id);
    if !(entries.lan || entries.public) {
        return Ok(credentials_pending.then_some(EntryBlock::CredentialsNotIssued));
    }
    let domain_ready = match &gateway.domain {
        Some(domain) => {
            let view = domain.view().await.map_err(|cause| {
                keyed(
                    ClientsFailure::PluginUnavailable,
                    "clients-switch-domain-read",
                    vec![("error", format!("{cause:#}"))],
                )
            })?;
            view.suffix.is_some() && certificate_ready(&view.certificate)
        }
        None => false,
    };
    if !domain_ready {
        return Ok(Some(EntryBlock::NoDomain));
    }
    if entries.lan
        && gateway
            .entry
            .as_ref()
            .is_none_or(|entry| !entry.lan().usable())
    {
        return Ok(Some(EntryBlock::LanUnavailable));
    }
    let route = gateway
        .plugins
        .route(&client.id.slug(), "/")
        .ok_or_else(|| {
            keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-no-route",
                vec![("plugin", client.id.to_string())],
            )
        })?;
    match &route.clients {
        Some(http) => {
            if http.http.auth.app.is_some() {
                match gateway
                    .plugins
                    .clients_setup_done(&client.id, http, gateway.notices.as_ref())
                    .await
                {
                    SetupCheck::Pending => return Ok(Some(EntryBlock::SetupPending)),
                    SetupCheck::Done => {}
                    SetupCheck::Unavailable => {
                        return Err(error(
                            ClientsFailure::PluginUnavailable,
                            "clients-switch-app-unavailable",
                        ));
                    }
                    SetupCheck::Undetermined(cause) => {
                        return Err(keyed(
                            ClientsFailure::PluginUnavailable,
                            "clients-switch-setup-check",
                            vec![("error", cause.to_string())],
                        ));
                    }
                }
            } else if credentials_pending {
                return Ok(Some(EntryBlock::CredentialsNotIssued));
            }
        }
        // 只声明 `webui.guests`：没有验证方式，等入口的域名和地址都齐了就能开。
        None if route.guests => {}
        None => {
            return Err(keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-no-route",
                vec![("plugin", client.id.to_string())],
            ));
        }
    }
    if entries.public && !gateway.public_ingress_configured {
        return Ok(Some(EntryBlock::IngressNotConfigured));
    }
    if entries.public && !gateway.public_access_enabled() {
        return Ok(Some(EntryBlock::PublicAccessOff));
    }
    Ok(None)
}
