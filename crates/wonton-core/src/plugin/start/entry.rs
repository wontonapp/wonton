//! 启动入口：拒绝忙/重建中的插件，按 gate 走一遍启动，并把结果写回插件表。

use std::sync::Arc;

use crate::l10n;

use super::super::health_gate::Gate;
use super::super::languages::Languages;
use super::super::manager::{InstallError, PluginManager, PluginView, busy, detached};
use super::super::manifest::PluginId;

impl PluginManager {
    /// 请求断开也完成启动；成功前检查容器就绪、网页入口及插件身份配置。
    /// 返回 `probe`:刚启动了模型使用方时由调用方补一轮一次性探测(见 model_health)。
    pub async fn start_detached(
        self: &Arc<Self>,
        id: PluginId,
    ) -> Result<PluginView, InstallError> {
        let this = Arc::clone(self);
        let started_id = id.clone();
        let closing = Arc::clone(&this);
        let langs = this.owner_languages();
        this.reject_busy_or_rebuilding(&id, &langs)?;
        let (view, probe) = detached(async move {
            let _changing = this.dependencies.changing.lock().await;
            this.start(&started_id).await
        })
        .await?;
        // 启动已成功：补共享密码、重试待完成的凭据操作、对账旧值；不拖启动返回。
        let reconciling = Arc::clone(self);
        let reconciled = id.clone();
        tokio::spawn(async move {
            reconciling.reconcile_credentials(&reconciled).await;
        });
        if probe {
            closing.check_models_once(vec![id]).await;
        }
        Ok(view)
    }

    /// 与 uninstall 的 `check_uninstall_state` 同形：先把忙/重建中的插件拒掉，再排队等
    /// `dependencies.changing` 锁——不然并发的 start 会等前一个操作做完才被 `begin_start` 拦下，
    /// 这期间它会在过期的状态上继续动手（并发卸载测试的第二个断言）。
    pub(in crate::plugin) fn reject_busy_or_rebuilding(
        &self,
        id: &PluginId,
        langs: &Languages,
    ) -> Result<(), InstallError> {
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
                "plugin-install-conflict-rebuilding",
                &[("id", id.to_string().into())],
            )));
        }
        Ok(())
    }

    pub(in crate::plugin) async fn start(
        &self,
        id: &PluginId,
    ) -> Result<(PluginView, bool), InstallError> {
        self.start_with_gate(id, Gate::StartPeriod, true).await
    }

    pub(in crate::plugin) async fn start_with_gate(
        &self,
        id: &PluginId,
        gate: Gate,
        manual: bool,
    ) -> Result<(PluginView, bool), InstallError> {
        tracing::info!(plugin = %id, operation = "start", phase = "start", manual, "插件启动开始");
        let result = self.start_with_gate_locked(id, gate, manual).await;
        match &result {
            Ok(_) => tracing::info!(
                plugin = %id,
                operation = "start",
                phase = "finish",
                result = "succeeded",
                "插件启动完成"
            ),
            Err(error) => tracing::error!(
                plugin = %id,
                operation = "start",
                phase = "finish",
                result = "failed",
                error_kind = error.kind(),
                reason = %error,
                "插件启动失败"
            ),
        }
        result
    }

    async fn start_with_gate_locked(
        &self,
        id: &PluginId,
        gate: Gate,
        manual: bool,
    ) -> Result<(PluginView, bool), InstallError> {
        let langs = self.owner_languages();
        self.check_not_upgrading(&langs)?;
        let before = self.begin_start(id, &langs)?;
        let result = async {
            let replacement = self.prepare_start(id, manual)?;
            self.start_existing(id, &before, &langs, gate, replacement)
                .await
        }
        .await;
        let result = match result {
            Ok(started) => {
                let journal = match started
                    .deployed
                    .as_ref()
                    .and_then(|deployed| deployed.problem.as_ref())
                {
                    Some(reason) => {
                        self.recovery_failed(id, &InstallError::Unhealthy(reason.clone()))
                    }
                    None => self.recovery_complete(id),
                };
                journal.map(|()| started)
            }
            Err(error) => match self.recovery_failed(id, &error) {
                Ok(()) => Err(error),
                Err(journal) => Err(error.with_note(&langs, &journal.to_string())),
            },
        };
        let (result, recovered) = self.finish_start(id, result, &langs);
        self.lan.end(id);
        self.changed();
        let (mut view, probe) = result?;
        if recovered {
            let manifest = self
                .plugins
                .read()
                .expect("插件表锁中毒")
                .get(id)
                .and_then(|entry| entry.listed.as_ref())
                .map(|listed| listed.manifest.clone());
            if let Some(manifest) = manifest {
                self.capabilities_installed(&manifest, &[], true).await?;
                if let Some(entry) = self.plugins.read().expect("插件表锁中毒").get(id) {
                    view = self.view(id, entry);
                }
            }
        }
        Ok((view, probe))
    }
}
