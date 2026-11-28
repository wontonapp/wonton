//! 回滚：停掉新版本的核心、从备份恢复文件和数据、把组件和核心配回旧镜像。
use wonton_protocol::CoreUpgradeFailure as Failure;

use super::super::CORE_SERVICE;
use super::super::backup;
use super::super::components;
use super::super::state::Outcome;
use super::Updater;
use super::fail::Halt;
use super::halt;

impl Updater<'_> {
    pub(super) async fn rolling_back(&mut self) -> Result<(), Halt> {
        let limit = self.state.phase_limit_at();
        let left = limit.saturating_sub(self.host.now());
        if left == 0 {
            return Err(halt(
                Failure::TimedOut,
                self.msg("upgrade-rollback-timed-out", &[]),
            ));
        }
        let Some(dir) = self.state.backup_dir.clone() else {
            return Err(halt(
                Failure::Upstream,
                self.msg("upgrade-no-backup-dir", &[]),
            ));
        };
        let from = self.state.from.image.clone();
        // 新版本的核心可能没起来，也可能正在反复重启：停掉它再动它的数据。
        for container in self
            .containers()
            .await?
            .iter()
            .filter(|c| c.service == CORE_SERVICE)
        {
            self.host.stop(&container.name).await.map_err(|e| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-stop-core-failed",
                        &[("error", e.to_string().into())],
                    ),
                )
            })?;
        }
        backup::restore_files(&self.layout, &dir, &self.langs).map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-restore-failed",
                    &[("error", format!("{e:#}").into())],
                ),
            )
        })?;
        components::prepare(self.host, &from, &self.langs)
            .await
            .map_err(|e| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-components-failed",
                        &[("target", "old".into()), ("error", e.to_string().into())],
                    ),
                )
            })?;
        self.up(left).await?;
        let recorded = self.state.from.image_id.as_deref();
        self.verify_core_image(&from, recorded).await?;
        self.finish(Outcome::RolledBack, None)?;
        Ok(())
    }
}
