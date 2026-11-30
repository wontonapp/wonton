//! 安装失败的回滚：记录失败阶段并上报清理错误。

use crate::l10n;

use super::super::install_failure::RetryInstall;
use super::super::languages::Languages;
use super::super::lifecycle::Undo;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::PluginId;

impl PluginManager {
    pub(in crate::plugin) async fn rollback_installed(
        &self,
        id: &PluginId,
        mut undo: Undo,
        cause: &wonton_protocol::InstallFailure,
        retry: Option<&RetryInstall>,
        langs: &Languages,
    ) -> Vec<String> {
        let stage = undo.final_stage.unwrap_or_else(|| self.install_stage(id));
        tracing::warn!(plugin = %id, ?stage, kind = %cause.kind, error = %cause.message,
            failed_plugin = %cause.failed_plugin_id, cleanup_result = "pending",
            "Plugin installation failed; starting rollback");
        undo.keep_bot_data();
        let failures = self.rollback(undo, langs).await;
        let mut failure = cause.clone();
        failure.stage = stage;
        failure.cleanup_errors.extend(failures.iter().cloned());
        self.retain_install_failure_with_retry(id, failure, None, retry.cloned(), langs);
        failures
    }

    pub(in crate::plugin) fn install_rollback_error(
        &self,
        error: InstallError,
        failures: Vec<String>,
        langs: &Languages,
    ) -> InstallError {
        if failures.is_empty() {
            error
        } else {
            error.with_note(
                langs,
                &l10n::text(
                    langs,
                    "plugin-install-rollback-unfinished",
                    &[("failures", l10n::list(langs, &failures).into())],
                ),
            )
        }
    }
}
