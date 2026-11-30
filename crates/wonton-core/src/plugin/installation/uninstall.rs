//! 卸载：状态检查、入口关闭、拆除，拆除失败时标成降级。

use std::sync::Arc;

use crate::l10n;

use super::super::languages::Languages;
use super::super::manager::{
    InstallError, PluginManager, PluginStatus, UninstallReport, busy, detached, now_secs,
};
use super::super::manifest::PluginId;

impl PluginManager {
    /// 同 [`Self::uninstall`]，但在独立的任务里执行（见 [`detached`]）：网关和 MCP 总线都经这里卸载。
    pub async fn uninstall_detached(
        self: &Arc<Self>,
        id: PluginId,
        purge: bool,
        providers: Vec<String>,
        approve_connections: bool,
        langs: Languages,
    ) -> Result<UninstallReport, InstallError> {
        let this = Arc::clone(self);
        detached(async move {
            this.uninstall_with_providers(&id, purge, providers, approve_connections, &langs)
                .await
        })
        .await
    }

    /// 卸载插件。`purge` 时一并删除命名卷和应用数据目录。
    pub async fn uninstall(
        &self,
        id: &PluginId,
        purge: bool,
        langs: &Languages,
    ) -> Result<UninstallReport, InstallError> {
        self.check_uninstall_state(id, langs)?;
        let _dependencies = self.dependencies.changing.lock().await;
        // 卸载链里一路到对账、清卷、清会话，调试构建的帧很大：放堆上，别挤占调用方的栈。
        Box::pin(self.uninstall_locked(id, purge, std::slice::from_ref(id), true, langs)).await
    }

    pub(in crate::plugin) fn check_uninstall_state(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<(), InstallError> {
        self.check_not_upgrading(langs)?;
        if self.failed_install(id) {
            return Ok(());
        }
        let users = self.hosted_users(id);
        if !users.is_empty() {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-hosted-provider-in-use",
                &[("plugins", users.join(", ").into())],
            )));
        }
        let plugins = self.plugins.read().expect("插件表锁中毒");
        let entry = plugins
            .get(id)
            .ok_or_else(|| InstallError::not_installed(langs, id))?;
        if let Some(error) = busy(id, &entry.status, langs) {
            return Err(error);
        }
        if self.lan.is_rebuilding(id) {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-lan-rebuilding",
                &[("id", id.to_string().into())],
            )));
        }
        drop(plugins);
        if self.egress_config()?.source == wonton_protocol::EgressProxySource::Plugin
            && self.egress_provider_id().as_ref() == Some(id)
        {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-egress-proxy-in-use",
                &[],
            )));
        }
        Ok(())
    }

    pub(in crate::plugin) async fn uninstall_locked(
        &self,
        id: &PluginId,
        purge: bool,
        removing: &[PluginId],
        approve_connections: bool,
        langs: &Languages,
    ) -> Result<UninstallReport, InstallError> {
        self.check_uninstall_state(id, langs)?;
        if self.failed_install(id) {
            return self.clear_failed_install(id, purge, langs).await;
        }
        self.check_uninstall_dependencies(removing, approve_connections, langs)?;
        self.begin_uninstall(id, langs).await?;
        self.changed();
        tracing::info!(plugin = %id, operation = "uninstall", phase = "start", purge, "插件卸载开始");
        let removed = async {
            self.revoke_dependency_keys(id, langs).await?;
            self.teardown(id, purge, langs).await
        }
        .await;
        match removed {
            Ok(report) => {
                self.clear_oom(id);
                self.lan.clear_degraded(id);
                self.forget_bot_sync(id);
                self.plugins.write().expect("插件表锁中毒").remove(id);
                self.tool_policy().forget_plugin(id.as_str());
                self.remove_capability_records(id, removing, approve_connections, langs)
                    .await?;
                self.changed();
                tracing::info!(
                    plugin = %id,
                    operation = "uninstall",
                    phase = "finish",
                    result = "succeeded",
                    purge,
                    "插件卸载完成"
                );
                Ok(report)
            }
            Err(e) => {
                tracing::error!(
                    plugin = %id,
                    operation = "uninstall",
                    phase = "finish",
                    result = "failed",
                    purge,
                    error_kind = e.kind(),
                    reason = %e,
                    "插件卸载未完成"
                );
                let reason = l10n::text(
                    langs,
                    "plugin-install-uninstall-unfinished",
                    &[("error", e.to_string().into())],
                );
                self.set(id, PluginStatus::Degraded { reason }, Some(None));
                Err(e)
            }
        }
    }
    async fn begin_uninstall(&self, id: &PluginId, langs: &Languages) -> Result<(), InstallError> {
        let _changing = self.egress.changing.lock().await;
        if self.egress_config()?.source == wonton_protocol::EgressProxySource::Plugin
            && self.egress_provider_id().as_ref() == Some(id)
        {
            return Err(InstallError::Conflict(l10n::text(
                langs,
                "plugin-install-conflict-egress-proxy-in-use",
                &[],
            )));
        }
        let gateway = self.clients_gateway();
        let _clients = match &gateway {
            Some(gateway) => Some(gateway.clients_apply.lock().await),
            None => None,
        };
        let _pass = self.lan.pass.lock().await;
        {
            let plugins = self.plugins.read().expect("插件表锁中毒");
            let entry = plugins
                .get(id)
                .ok_or_else(|| InstallError::not_installed(langs, id))?;
            if let Some(error) = busy(id, &entry.status, langs) {
                return Err(error);
            }
            if self.lan.is_rebuilding(id) {
                return Err(InstallError::Conflict(l10n::text(
                    langs,
                    "plugin-install-conflict-lan-rebuilding",
                    &[("id", id.to_string().into())],
                )));
            }
        }
        if let Some(gateway) = &gateway {
            crate::clients::apply::close_for_uninstall(gateway, id)
                .await
                .map_err(|error| {
                    InstallError::UpstreamUnavailable(error.localized_message(langs))
                })?;
        } else {
            // 记录坏了的插件也要能卸，读到不行就按没有入口继续（只记一条），不把卸载一直挡在这里。
            match self.store.load(id) {
                Ok(Some(record)) if record.clients_entries.lan || record.clients_entries.public => {
                    return Err(InstallError::UpstreamUnavailable(
                        "入口控制未接入，无法确认插件入口已关闭".to_owned(),
                    ));
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(plugin = %id, %error, "插件记录读不了，按没有入口继续卸载");
                }
            }
        }
        {
            let mut plugins = self.plugins.write().expect("插件表锁中毒");
            let entry = plugins
                .get_mut(id)
                .ok_or_else(|| InstallError::not_installed(langs, id))?;
            if let Some(e) = busy(id, &entry.status, langs) {
                return Err(e);
            }
            if self.lan.is_rebuilding(id) {
                return Err(InstallError::Conflict(l10n::text(
                    langs,
                    "plugin-install-conflict-lan-rebuilding",
                    &[("id", id.to_string().into())],
                )));
            }
            // 分享线（revoke_plugin_shares）的语义：卸载时撤销别人对本插件的分享，main 的卸载也在这做。
            self.revoke_plugin_shares(id)?;
            entry.status = PluginStatus::Uninstalling;
            entry.checked_at = now_secs();
        }
        // 完成入口关闭后记录不可再由开关改变（插件已标为 Uninstalling）。
        drop(_pass);
        drop(_clients);
        drop(_changing);
        Ok(())
    }
}
