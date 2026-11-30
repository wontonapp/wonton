//! 核心自身的升级：状态、选择版本、开始和撤销。

use super::*;

impl CoreApi {
    /// 升级的接口都回 [`CoreUpgradeStatus`]；被拒绝的原因（`changed`、`busy`……）比插件的失败分类细，要原样保留。
    pub(crate) async fn core_upgrade(
        &self,
        method: Method,
        segments: &[&str],
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> Result<CoreUpgradeStatus, CoreUpgradeProblem> {
        let (status, bytes) = self
            .exchange(
                method,
                self.url(segments, &[]),
                body,
                "application/json",
                timeout,
            )
            .await
            .map_err(|problem| CoreUpgradeProblem {
                reason: CoreUpgradeFailure::TransportUnavailable,
                message: problem.message,
            })?;
        if status >= 400 {
            return Err(upgrade_error(status, &bytes));
        }
        serde_json::from_slice(&bytes).map_err(|e| CoreUpgradeProblem {
            reason: CoreUpgradeFailure::Protocol,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-invalid-response",
                reason = e.to_string()
            ),
        })
    }
}
