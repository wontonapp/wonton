use std::sync::Arc;

use reqwest::Method;
use wonton_protocol::{CoreUpgradeFailure, CoreUpgradeProblem, CoreUpgradeStatus};

use super::super::api::{READ_TIMEOUT, SOURCE_TIMEOUT};
use super::super::{PluginsLink, lock};
use super::local::now_ms;

pub(super) const PATH: [&str; 2] = ["core", "upgrade"];
pub(super) const CHECK_PATH: [&str; 3] = ["core", "upgrade", "check"];

impl PluginsLink {
    pub(super) async fn upgrade_call(
        &self,
        method: Method,
        segments: &[&str],
        body: Option<Vec<u8>>,
    ) -> Result<CoreUpgradeStatus, CoreUpgradeProblem> {
        let api = self.api().map_err(|problem| CoreUpgradeProblem {
            reason: CoreUpgradeFailure::TransportUnavailable,
            message: problem.message,
        })?;
        let timeout = if method == Method::GET {
            READ_TIMEOUT
        } else {
            SOURCE_TIMEOUT
        };
        api.core_upgrade(method, segments, body, timeout).await
    }

    /// 把取状态的结果写进去。其间发起、取消或者换了服务器时不算数。
    pub(super) fn settle_core_upgrade(
        self: &Arc<Self>,
        epoch: u64,
        result: Result<CoreUpgradeStatus, CoreUpgradeProblem>,
    ) {
        let phase_changed = {
            let mut local = lock(&self.upgrade);
            if local.epoch != epoch {
                return;
            }
            match result {
                Ok(status) => {
                    let version = status.current.version.clone();
                    let changed = local.accept(status, now_ms());
                    drop(local);
                    self.server_version.seed(version);
                    changed
                }
                Err(problem) => {
                    local.reject(problem);
                    false
                }
            }
        };
        if phase_changed {
            self.save_core_upgrade();
        }
        self.publish_core_upgrade();
        self.follow_core_upgrade();
    }
}
