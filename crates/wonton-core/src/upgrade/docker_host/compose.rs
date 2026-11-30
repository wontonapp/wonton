//! 跑镜像里的 `docker-compose`：环境、时限和错误文字。

use std::process::Stdio;
use std::time::Duration;

use super::super::host::Result;
use super::DockerHost;
use super::errors::{failed, tail};
use crate::l10n;

/// 核心镜像里的 compose（`deploy/dev/core/Dockerfile`）。
pub const COMPOSE_BIN: &str = "/usr/local/bin/docker-compose";
/// `--wait-timeout` 之外还要等停止宽限（Tuwunel 5 分钟）：超过这么久还没退就杀掉 compose。
pub(super) const COMPOSE_GRACE: Duration = Duration::from_secs(330);
/// compose 的 `down` 的时限。
pub(super) const COMPOSE_DOWN: Duration = Duration::from_secs(330);

impl DockerHost {
    /// compose 里环境变量优先于 `.env`：不能带任何 `WONTON_*`，带着旧的 `WONTON_CORE_IMAGE` 就换不了镜像。
    pub(super) async fn compose(&self, args: &[String], limit: Duration) -> Result<()> {
        let mut command = tokio::process::Command::new(&self.compose);
        command
            .env_clear()
            .env("PATH", "/usr/local/bin:/usr/bin:/bin")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for key in ["DOCKER_HOST", "HOME"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        let langs = self.langs();
        let child = command.spawn().map_err(|e| {
            failed(l10n::text(
                &langs,
                "upgrade-compose-run-failed",
                &[
                    ("path", self.compose.display().to_string().into()),
                    ("error", e.to_string().into()),
                ],
            ))
        })?;
        let output = tokio::time::timeout(limit, child.wait_with_output())
            .await
            .map_err(|_| {
                failed(l10n::text(
                    &langs,
                    "upgrade-compose-timed-out",
                    &[("seconds", limit.as_secs().to_string().into())],
                ))
            })?
            .map_err(|e| {
                failed(l10n::text(
                    &langs,
                    "upgrade-compose-wait-failed",
                    &[("error", e.to_string().into())],
                ))
            })?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(failed(l10n::text(
            &langs,
            "upgrade-compose-failed",
            &[
                ("status", output.status.to_string().into()),
                ("error", tail(stderr.trim()).into()),
            ],
        )))
    }
}
