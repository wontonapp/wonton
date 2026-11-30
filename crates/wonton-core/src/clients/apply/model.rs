//! 把当前开关重算成入口模型：收集公开和局域网入口的标签，交给入口容器应用。

use std::collections::BTreeSet;

use super::{ApplyError, error, keyed};
use crate::clients::state::Kind;
use crate::entry_settings::EntrySettings;
use crate::gateway::Gateway;
use crate::plugin::manifest::PluginId;
use wonton_protocol::ClientsFailure;

pub(super) async fn apply_model(
    gateway: &Gateway,
    opening: Option<(&PluginId, Kind)>,
) -> Result<(), ApplyError> {
    let Some(entry) = gateway.entry.as_ref() else {
        return Err(error(
            ClientsFailure::CoreNotInContainer,
            "clients-switch-container",
        ));
    };
    let settings = EntrySettings::load(entry.install_dir()).map_err(|cause| {
        keyed(
            ClientsFailure::IngressUnavailable,
            "clients-switch-settings-read",
            vec![("error", format!("{cause:#}"))],
        )
    })?;
    let Some(settings) = settings else {
        return Err(error(
            ClientsFailure::IngressUnavailable,
            "clients-switch-settings-missing",
        ));
    };
    let (public, lan) = labels(gateway, opening)?;
    entry
        .apply_clients_model(&settings, gateway.public_access_enabled(), public, lan)
        .await
        .map_err(|cause| {
            keyed(
                ClientsFailure::IngressUnavailable,
                "clients-switch-apply",
                vec![("error", cause.to_string())],
            )
        })
}

fn labels(
    gateway: &Gateway,
    opening: Option<(&PluginId, Kind)>,
) -> Result<(Vec<String>, Vec<String>), ApplyError> {
    let mut public = BTreeSet::new();
    let mut assigned = BTreeSet::new();
    let mut lan = BTreeSet::new();
    for file in gateway.plugins.store().load_all().map_err(|cause| {
        keyed(
            ClientsFailure::PluginUnavailable,
            "clients-switch-records-read",
            vec![("error", format!("{cause}"))],
        )
    })? {
        // 坏记录只少它自己的路由；不能让它挡住别的插件的开关和对账。打开的那条
        // 记录坏了的话，前面的 find_client 已经报过错。
        let mut record = match file.record {
            Ok(record) => record,
            Err(error) => {
                tracing::warn!(plugin = %file.id, %error, "插件记录读不了，重算入口时跳过");
                continue;
            }
        };
        if let Some((id, kind)) = opening
            && *id == file.id
        {
            match kind {
                Kind::Lan => record.clients_entries.lan = true,
                Kind::Public => record.clients_entries.public = true,
            }
        }
        if !record.clients_entries.public && !record.clients_entries.lan {
            continue;
        }
        let label = record.entry_label.ok_or_else(|| {
            keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-no-label",
                vec![("plugin", file.id.to_string())],
            )
        })?;
        if !assigned.insert(label.clone()) {
            return Err(keyed(
                ClientsFailure::PluginUnavailable,
                "clients-switch-label-conflict",
                vec![("label", label.clone())],
            ));
        }
        if record.clients_entries.public {
            public.insert(label.clone());
        }
        if record.clients_entries.lan {
            lan.insert(label);
        }
    }
    Ok((public.into_iter().collect(), lan.into_iter().collect()))
}
