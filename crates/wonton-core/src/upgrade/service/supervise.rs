//! 看住升级器：升级没结束时保持冻结，升级器不在了就写结果。

use wonton_protocol::CoreUpgradeFailure as Failure;

use super::super::state::{self, Outcome, UpgradeState, WATCHDOG_MARGIN, problem};
use super::super::{UPDATER_CONTAINER, backup};
use super::Upgrades;
use crate::l10n;

impl Upgrades {
    /// 看一眼这次升级：更新冻结的状态；升级器不在了就写结果，每条路最后都要有结果。
    pub async fn supervise(&self) {
        let langs = self.owner_languages();
        let last = match self.read_state(&langs) {
            Ok(Some(last)) => last,
            Ok(None) => {
                self.frozen.send_replace(false);
                return;
            }
            Err(e) => {
                tracing::error!(error = %e, "读不懂升级状态文件");
                return;
            }
        };
        self.frozen.send_replace(last.freezes_plugins());
        if last.is_ended() || !self.config.is_installed() {
            return;
        }
        match self.host.container(UPDATER_CONTAINER).await {
            Ok(None) => self.updater_gone(&last.id),
            Ok(Some(updater)) if !updater.running && updater.restart_disabled => {
                self.updater_gone(&last.id);
            }
            Ok(Some(updater)) => {
                self.watchdog(&last, updater.running, updater.restart_disabled)
                    .await
            }
            // 查不了容器时不下结论：宿主刚重启时它可能还没被 Docker 拉起来。
            Err(e) => tracing::warn!(error = %e, "查升级器容器失败"),
        }
    }

    /// 升级器跑不到自己的判断时（比如启动就崩）的兜底。还在运行就先不动它：compose 做到一半被杀更糟。
    async fn watchdog(&self, last: &UpgradeState, running: bool, restart_disabled: bool) {
        let now = self.host.now();
        let margin = WATCHDOG_MARGIN.as_secs();
        let limit = last.phase_limit_at();
        if now <= limit + margin {
            return;
        }
        if !restart_disabled && let Err(e) = self.host.disable_restart(UPDATER_CONTAINER).await {
            tracing::error!(error = %e, "把升级器的重启策略改成 no 失败");
        }
        if running && now > limit + 2 * margin {
            tracing::error!(phase = ?last.phase, "升级器卡死了，停掉它");
            match self.host.stop(UPDATER_CONTAINER).await {
                Ok(()) => self.updater_gone(&last.id),
                Err(e) => tracing::error!(error = %e, "停升级器失败"),
            }
        }
    }

    /// 查完容器后重读：升级器先写结果再改重启策略、再退出，这样盖不掉它写的结果。
    fn updater_gone(&self, id: &str) {
        let langs = self.owner_languages();
        let path = self.layout().state_path();
        let write = || -> anyhow::Result<()> {
            let Some(mut last) = state::load(&path, &langs)? else {
                return Ok(());
            };
            if last.id != id || last.is_ended() {
                return Ok(());
            }
            if let Some(dir) = &last.backup_dir
                && dir.exists()
            {
                backup::mark_keep(dir)?;
            }
            last.result = Some(Outcome::Unknown);
            let message = l10n::text(
                &langs,
                "upgrade-updater-gone",
                &[("phase", format!("{:?}", last.phase).into())],
            );
            last.problem = Some(problem(Failure::UpdaterFailed, message));
            state::save(&path, &last, &langs)
        };
        match write() {
            Ok(()) => {
                self.frozen.send_replace(false);
            }
            Err(e) => tracing::error!(error = %format!("{e:#}"), "写升级结果失败"),
        }
    }
}
