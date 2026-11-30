//! 用户打开或关闭一个入口：先检查、再改记录和入口模型，改动了对外地址就重启用到它的服务，失败逐项回滚。

use super::checks::{check_can_open, find_client};
use super::model::apply_model;
use super::{Applied, ApplyError, error};
use crate::clients::state::Kind;
use crate::gateway::Gateway;
use crate::plugin::manifest::PluginId;
use crate::plugin::store::InstalledRecord;
use wonton_protocol::{ClientsFailure, EntryBlock};

pub(crate) async fn set_entry(
    gateway: &Gateway,
    id: &PluginId,
    kind: Kind,
    enabled: bool,
) -> Result<Applied, ApplyError> {
    let _serial = gateway.clients_apply.lock().await;
    let client = find_client(gateway, id)?;
    if enabled {
        check_can_open(gateway, &client, kind).await?;
    }

    let _record = gateway.plugins.clients_record_lock().await;
    // 验证可能会等待 setup 检查；重新确认插件仍然存在后再修改记录。
    find_client(gateway, id)?;
    let before = client.record.clone();
    let after = switched(&before, kind, enabled);
    // 规范对外地址变了就得重启用到它的服务；没变的不动（ADR-0089 第 5 节）。
    let value_changed =
        external_url_of(gateway, &before).await != external_url_of(gateway, &after).await;
    if enabled {
        apply_model(gateway, Some((id, kind))).await?;
        if let Err(message) = gateway.plugins.update_client_entry(id, kind, true) {
            let mut failure = error(ClientsFailure::PluginUnavailable, message);
            if let Err(rollback) = apply_model(gateway, None).await {
                failure.note("clients-switch-rollback-entry", rollback);
            }
            return Err(failure);
        }
    } else {
        let old = gateway
            .plugins
            .update_client_entry(id, kind, false)
            .map_err(|message| error(ClientsFailure::PluginUnavailable, message))?;
        if let Err(mut failure) = apply_model(gateway, None).await {
            if let Err(rollback) = gateway.plugins.restore_client_entry(&old) {
                failure.note(
                    "clients-switch-rollback-switch",
                    error(ClientsFailure::PluginUnavailable, rollback),
                );
            }
            return Err(failure);
        }
    }
    let mut restarts = false;
    if value_changed {
        match rebuild_external_url(gateway, &after).await {
            Ok(did) => restarts = did,
            Err(mut failure) => {
                // 重启失败：开关、入口模型和容器都退回原样，回不去的逐项写进详情。
                if let Err(rollback) = gateway.plugins.restore_client_entry(&before) {
                    failure.note(
                        "clients-switch-rollback-switch",
                        error(ClientsFailure::PluginUnavailable, rollback),
                    );
                } else {
                    if let Err(rollback) = apply_model(gateway, None).await {
                        failure.note("clients-switch-rollback-entry", rollback);
                    }
                    let _ = rebuild_external_url(gateway, &before).await;
                }
                return Err(failure);
            }
        }
    }
    // 开启只在配置应用成功后发布；关闭先撤销连接，失败回滚也不能复活旧连接。
    gateway.plugins.publish_client_entries();
    Ok(Applied {
        blocked: (kind == Kind::Public && enabled && !gateway.public_access_enabled())
            .then_some(EntryBlock::PublicAccessOff),
        restarts,
    })
}

fn switched(record: &InstalledRecord, kind: Kind, enabled: bool) -> InstalledRecord {
    let mut next = record.clone();
    match kind {
        Kind::Lan => next.clients_entries.lan = enabled,
        Kind::Public => next.clients_entries.public = enabled,
    }
    next
}

async fn external_url_of(gateway: &Gateway, record: &InstalledRecord) -> Option<String> {
    crate::clients::external_url::for_record(gateway, record).await
}

async fn rebuild_external_url(
    gateway: &Gateway,
    record: &InstalledRecord,
) -> Result<bool, ApplyError> {
    gateway
        .plugins
        .rebuild_external_url_users(record)
        .await
        .map_err(|cause| error(ClientsFailure::PluginUnavailable, cause.to_string()))
}
