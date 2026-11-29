use std::sync::Arc;

use reqwest::Method;
use wonton_l10n::l10n;
use wonton_protocol::{
    CoreError, CoreUpgradeCheckRequest, CoreUpgradeFailure, CoreUpgradeProblem, CoreUpgradeRequest,
    CoreUpgradeStage, CoreUpgradeStatus, PluginAction,
};

use super::super::{PluginsLink, lock};
use super::call::{CHECK_PATH, PATH};
use super::local::{CHECK_FOLLOW_UPS, now_ms};
use crate::l10n::{CATALOG, language};

impl PluginsLink {
    pub(crate) fn dispatch_core_upgrade(
        self: &Arc<Self>,
        action: PluginAction,
    ) -> Result<(), CoreError> {
        match action {
            PluginAction::RefreshCoreUpgrade { manual } => {
                self.refresh_core_upgrade(manual);
                Ok(())
            }
            PluginAction::StartCoreUpgrade { digest } => self.start_core_upgrade(digest),
            PluginAction::CancelCoreUpgrade => self.cancel_core_upgrade(),
            PluginAction::SkipCoreUpgrade { digest } => {
                self.skip_core_upgrade(digest);
                Ok(())
            }
            _ => Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "plugins-core-upgrade-invalid-action"),
            }),
        }
    }

    /// `RefreshCoreUpgrade`：打开升级页（`manual` 为假）或者点“检查”。
    fn refresh_core_upgrade(self: &Arc<Self>, manual: bool) {
        if self.connecting() {
            return;
        }
        let epoch = {
            let mut local = lock(&self.upgrade);
            local.manual = manual;
            local.follow_ups = CHECK_FOLLOW_UPS;
            local.epoch
        };
        self.publish_core_upgrade();
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            let body = serde_json::to_vec(&CoreUpgradeCheckRequest { manual }).ok();
            let checked = link.upgrade_call(Method::POST, &CHECK_PATH, body).await;
            link.settle_core_upgrade(epoch, checked);
        });
    }

    /// `StartCoreUpgrade`。
    fn start_core_upgrade(self: &Arc<Self>, digest: String) -> Result<(), CoreError> {
        let epoch = {
            let mut local = lock(&self.upgrade);
            if local.requesting || local.running_run().is_some() {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "plugins-core-upgrade-already-running"),
                });
            }
            local.requesting = true;
            local.problem = None;
            local.epoch += 1;
            local.epoch
        };
        self.publish_core_upgrade();
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            let body = serde_json::to_vec(&CoreUpgradeRequest { digest }).ok();
            let sent = link.upgrade_call(Method::POST, &PATH, body).await;
            link.finish_start(epoch, sent).await;
        });
        Ok(())
    }

    /// 发起的结果。被拒绝或者断开时重新取一次状态：`changed` 要新的版本，断开时可能已经开始了。
    async fn finish_start(
        self: &Arc<Self>,
        epoch: u64,
        sent: Result<CoreUpgradeStatus, CoreUpgradeProblem>,
    ) {
        let (fetched, refused) = match sent {
            Ok(status) => (Ok(status), None),
            Err(problem) => {
                let fetched = self.upgrade_call(Method::GET, &PATH, None).await;
                (fetched, Some(start_problem(problem)))
            }
        };
        let current_epoch = {
            let mut local = lock(&self.upgrade);
            if local.epoch != epoch {
                return;
            }
            local.requesting = false;
            local.epoch += 1;
            local.epoch
        };
        self.settle_core_upgrade(current_epoch, fetched);
        if let Some(problem) = refused {
            let mut local = lock(&self.upgrade);
            if local.running_run().is_none() {
                local.problem = Some(problem);
            }
            drop(local);
            self.publish_core_upgrade();
        }
    }

    /// `CancelCoreUpgrade`。
    fn cancel_core_upgrade(self: &Arc<Self>) -> Result<(), CoreError> {
        let (epoch, run) = {
            let mut local = lock(&self.upgrade);
            let cancellable = matches!(
                local.stage(now_ms()),
                CoreUpgradeStage::InProgress {
                    can_cancel: true,
                    ..
                }
            );
            let run = local.running_run().map(|run| run.id.clone());
            let (true, Some(run)) = (cancellable, run) else {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "plugins-core-upgrade-not-cancellable"),
                });
            };
            local.cancel_sent = Some(run.clone());
            local.epoch += 1;
            (local.epoch, run)
        };
        self.publish_core_upgrade();
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            let sent = link.upgrade_call(Method::DELETE, &PATH, None).await;
            if sent.is_err() {
                let mut local = lock(&link.upgrade);
                if local.cancel_sent.as_ref() == Some(&run) {
                    local.cancel_sent = None;
                }
            }
            match sent {
                Ok(status) => link.settle_core_upgrade(epoch, Ok(status)),
                Err(problem) => {
                    lock(&link.upgrade).problem = Some(problem);
                    link.publish_core_upgrade();
                }
            }
        });
        Ok(())
    }

    /// `SkipCoreUpgrade`：记在这台设备上，渠道上出了别的版本时重新提示。
    fn skip_core_upgrade(&self, digest: String) {
        lock(&self.upgrade).skipped = Some(digest);
        self.save_core_upgrade();
        self.publish_core_upgrade();
    }
}

/// 请求断开时核心可能已经开始了，这时不知道发起了没有。
fn start_problem(problem: CoreUpgradeProblem) -> CoreUpgradeProblem {
    if problem.reason != CoreUpgradeFailure::TransportUnavailable {
        return problem;
    }
    CoreUpgradeProblem {
        reason: problem.reason,
        message: l10n!(
            CATALOG,
            language(),
            "plugins-core-upgrade-start-uncertain",
            reason = problem.message
        ),
    }
}
