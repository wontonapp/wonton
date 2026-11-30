//! 卸载前关闭入口并撤销现存连接。

use super::model::apply_model;
use super::{ApplyError, error};
use crate::clients::state::Kind;
use crate::gateway::Gateway;
use crate::plugin::manifest::PluginId;
use wonton_protocol::ClientsFailure;

/// 调用方持有 clients_apply 和 lan.pass；卸载前关闭入口并撤销现存连接。
pub(crate) async fn close_for_uninstall(
    gateway: &Gateway,
    id: &PluginId,
) -> Result<(), ApplyError> {
    let Some(client) = gateway
        .plugins
        .client_plugins()
        .map_err(|message| error(ClientsFailure::PluginUnavailable, message))?
        .into_iter()
        .find(|client| client.id == *id)
    else {
        let open = gateway
            .plugins
            .route(&id.slug(), "/")
            .is_some_and(|route| route.clients.is_some() || route.guests);
        if open {
            apply_model(gateway, None).await?;
        }
        return Ok(());
    };
    if !client.record.clients_entries.lan && !client.record.clients_entries.public {
        return Ok(());
    }
    let old = gateway
        .plugins
        .update_client_entry(id, Kind::Lan, false)
        .map_err(|message| error(ClientsFailure::PluginUnavailable, message))?;
    let result = match gateway.plugins.update_client_entry(id, Kind::Public, false) {
        Ok(_) => apply_model(gateway, None).await,
        Err(message) => Err(error(ClientsFailure::PluginUnavailable, message)),
    };
    if let Err(mut failure) = result {
        if let Err(cause) = gateway.plugins.restore_client_entry(&old) {
            let rollback = error(ClientsFailure::PluginUnavailable, cause);
            failure.note("clients-switch-rollback-switch", rollback);
        }
        return Err(failure);
    }
    Ok(())
}
