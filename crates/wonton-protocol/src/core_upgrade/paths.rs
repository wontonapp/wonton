/// `GET` 取状态，`POST` 发起升级（[`CoreUpgradeRequest`]），`DELETE` 请求取消（回 202）。三个都带 [`CoreUpgradeStatus`]。
/// 被拒绝时的错误类型是 `changed`、`not_ready`、`busy`、`too_late`，见 [`CoreUpgradeFailure`] 的同名取值。
pub const CORE_UPGRADE_PATH: &str = "/_wonton/api/core/upgrade";

/// `POST` 马上查一次新版本（[`CoreUpgradeCheckRequest`]），回 [`CoreUpgradeStatus`]，结果在 `check` 里。
/// 有没结束的升级时不查，直接回当前状态，不算错误。
pub const CORE_UPGRADE_CHECK_PATH: &str = "/_wonton/api/core/upgrade/check";
