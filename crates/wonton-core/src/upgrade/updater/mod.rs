//! `wonton-core updater <安装目录> <数据目录>`：真正动手升级的一次性容器（ADR-0025）。镜像就是发起升级的那个核心的
//! 镜像：回滚的逻辑来自已知能用的旧版本。
//!
//! 每进入一个阶段先写状态文件，阶段都能重做：宿主重启、升级器崩溃后 Docker 把它拉起来，它按状态文件接着做。

use std::time::Duration;

use anyhow::Context;
use wonton_l10n::Arg;
use wonton_protocol::{
    CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase, CoreUpgradeProblem,
};

mod backing_up;
mod fail;
mod pull;

use self::fail::{Halt, halt};
use super::envfile::EnvFile;
use super::host::{Host, Mount, OneShot, ServiceContainer};
use super::observe::Baseline;
use super::state::{self, Layout, MAX_UPDATER_STARTS, OBSERVE, Outcome, UpgradeState, problem};
use super::{CORE_SERVICE, PROJECT, UPDATER_CONTAINER, backup, components};
use crate::l10n;
use crate::plugin::languages::Languages;

/// 拉镜像、观察时多久看一次。
pub(super) const POLL: Duration = Duration::from_secs(5);
/// 一次 `up` 最多等这么久。
pub(super) const UP_WAIT: u64 = 600;
/// 跑 `init`、`compose-images` 这种一下就结束的命令的时限。
pub(super) const QUICK_JOB: Duration = Duration::from_secs(5 * 60);
/// 备份的余量，和文件服务一样（ADR-0020）。
pub(super) const SPACE_MARGIN_PERCENT: u64 = 5;

/// 升级器的入口。`observe` 是观察多久，正式运行是 [`OBSERVE`]。文字按主人的语言写：App 的管理请求会把它存下来
/// （ADR-0043），升级器进程没有插件管理器，进来时已经读好。
pub async fn run(
    host: &dyn Host,
    layout: Layout,
    langs: Languages,
    observe: Duration,
) -> anyhow::Result<()> {
    let state = state::load(&layout.state_path(), &langs)?;
    if let Some(mut state) = state.filter(|s| !s.is_ended()) {
        state.updater_starts += 1;
        state::save(&layout.state_path(), &state, &langs)?;
        let mut updater = Updater {
            host,
            layout,
            langs,
            observe,
            state,
            resumed: true,
        };
        updater.drive().await?;
    }
    // 先写结果，再改重启策略，再退出：核心看到升级器不在了时，结果已经写下了。
    host.disable_restart(UPDATER_CONTAINER)
        .await
        .context("把升级器的重启策略改成 no")?;
    Ok(())
}

/// 正式运行时观察多久。
pub const fn observe_period() -> Duration {
    OBSERVE
}

struct Updater<'a> {
    host: &'a dyn Host,
    layout: Layout,
    langs: Languages,
    observe: Duration,
    state: UpgradeState,
    /// 这个阶段是升级器重启后接着做的，不是刚从上一个阶段走过来的。
    resumed: bool,
}

impl Updater<'_> {
    /// 这个进程写进状态文件的文字（App 的详情里显示）按主人的语言写（ADR-0043）。
    fn msg(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        l10n::text(&self.langs, id, args)
    }

    async fn drive(&mut self) -> anyhow::Result<()> {
        if self.state.updater_starts > MAX_UPDATER_STARTS {
            let crashed = problem(
                Failure::UpdaterFailed,
                self.msg("upgrade-updater-crashed", &[]),
            );
            self.handle(crashed).await?;
        }
        while !self.state.is_ended() {
            let step = match self.state.phase {
                Phase::Pulling => self.pulling().await,
                Phase::BackingUp => self.backing_up().await,
                Phase::Switching => self.switching().await,
                Phase::Starting => self.starting().await,
                Phase::Observing => self.observing().await,
                Phase::RollingBack => self.rolling_back().await,
                Phase::Other => Err(halt(
                    Failure::Protocol,
                    self.msg("upgrade-phase-unreadable", &[]),
                )),
            };
            self.resumed = false;
            match step {
                Ok(()) => {}
                Err(Halt::Problem(p)) => self.handle(p).await?,
                Err(Halt::Canceled) => self.finish(Outcome::Canceled, None)?,
                Err(Halt::Fatal(e)) => return Err(e),
            }
        }
        if self.state.result == Some(Outcome::Completed) {
            self.clean_up_after_completed().await;
        }
        Ok(())
    }

    fn enter(&mut self, phase: Phase) -> anyhow::Result<()> {
        self.state.enter(phase, self.host.now());
        self.save()
    }

    fn save(&self) -> anyhow::Result<()> {
        state::save(&self.layout.state_path(), &self.state, &self.langs)
    }

    fn finish(
        &mut self,
        outcome: Outcome,
        failure: Option<CoreUpgradeProblem>,
    ) -> anyhow::Result<()> {
        if outcome.keeps_backup()
            && let Some(dir) = &self.state.backup_dir
            && dir.exists()
        {
            backup::mark_keep(dir)?;
        }
        if failure.is_some() {
            self.state.problem = failure;
        }
        self.state.result = Some(outcome);
        tracing::info!(?outcome, problem = ?self.state.problem, "升级结束");
        self.save()
    }

    fn canceled(&self) -> bool {
        self.layout.cancel_path(&self.state.id).exists()
    }

    fn check_canceled(&self) -> Result<(), Halt> {
        if self.canceled() {
            return Err(Halt::Canceled);
        }
        Ok(())
    }

    async fn run_once(
        &self,
        name: &str,
        image: &str,
        cmd: &[&str],
        mounts: Vec<Mount>,
    ) -> Result<super::host::OneShotOutput, Halt> {
        let job = OneShot {
            name: name.to_owned(),
            image: image.to_owned(),
            entrypoint: None,
            cmd: cmd.iter().map(|c| (*c).to_owned()).collect(),
            mounts,
            timeout: QUICK_JOB,
        };
        self.host.run_once(&job).await.map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-run-in-image-failed",
                    &[
                        ("image", image.into()),
                        ("cmd", format!("{cmd:?}").into()),
                        ("error", e.to_string().into()),
                    ],
                ),
            )
        })
    }

    async fn switching(&mut self) -> Result<(), Halt> {
        self.window_left()?;
        self.switch_image().await?;
        self.enter(Phase::Starting)?;
        Ok(())
    }

    /// 改 `.env`，在新镜像里执行 `init`。重做也不怕：`init` 不动已有的密钥。
    async fn switch_image(&self) -> Result<(), Halt> {
        let path = self.layout.env_path();
        let env = EnvFile::read(&path).map_err(|e| halt(Failure::Upstream, format!("{e:#}")))?;
        if let Some(key) = env.missing_required_key() {
            return Err(halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-env-missing-key",
                    &[
                        ("path", path.display().to_string().into()),
                        ("key", key.into()),
                    ],
                ),
            ));
        }
        let domain = env.get("WONTON_BASE_DOMAIN").unwrap_or_default().to_owned();
        let target = self.state.to.image.clone();
        env.write_image(&path, &target)?;
        let install = self.layout.install_dir.display().to_string();
        let mounts = vec![
            Mount::same_path(&self.layout.install_dir, false),
            Mount::same_path(&self.layout.data_dir, true),
        ];
        let output = self
            .run_once(
                "wonton-updater-init",
                &target,
                &["init", &install, &domain],
                mounts,
            )
            .await?;
        if output.exit_code != 0 {
            // 跳不过去的版本在这里拒绝，并写明先升到哪个版本（已定 3）。
            let message = self.msg(
                "upgrade-init-failed",
                &[("error", output.stderr.trim().into())],
            );
            return Err(halt(Failure::InitFailed, message));
        }
        Ok(())
    }

    async fn starting(&mut self) -> Result<(), Halt> {
        let left = self.window_left()?;
        if self.resumed {
            self.switch_image().await?;
        }
        let target = self.state.to.image.clone();
        components::prepare(self.host, &target, &self.langs)
            .await
            .map_err(|e| {
                halt(
                    Failure::Upstream,
                    self.msg(
                        "upgrade-components-failed",
                        &[("target", "new".into()), ("error", e.to_string().into())],
                    ),
                )
            })?;
        self.up(left).await?;
        self.verify_core_image(&target, None).await?;
        self.enter(Phase::Observing)?;
        Ok(())
    }

    async fn up(&self, left: u64) -> Result<(), Halt> {
        let wait = Duration::from_secs(UP_WAIT.min(left));
        self.host
            .compose_up(&self.layout.install_dir, wait)
            .await
            .map_err(|e| {
                halt(
                    Failure::Unhealthy,
                    self.msg("upgrade-up-failed", &[("error", e.to_string().into())]),
                )
            })
    }

    /// 容器必须真的跑在 `image` 上：引用会被移走，比的是移不走的镜像 ID。`expected_id` 是升级开始时记下的实际镜像；
    /// 没有（旧版本写的状态文件）时按引用查本机镜像。
    async fn verify_core_image(&self, image: &str, expected_id: Option<&str>) -> Result<(), Halt> {
        let expected = match expected_id {
            Some(id) => id.to_owned(),
            None => self.local_image_id(image).await?,
        };
        let containers = self.containers().await?;
        match containers.iter().find(|c| c.service == CORE_SERVICE) {
            Some(core) if core.image_id == expected => Ok(()),
            Some(core) => Err(halt(
                Failure::Unhealthy,
                self.msg(
                    "upgrade-core-image-wrong",
                    &[
                        ("actual", core.image.as_str().into()),
                        ("actual_id", core.image_id.as_str().into()),
                        ("image", image.into()),
                        ("image_id", expected.as_str().into()),
                    ],
                ),
            )),
            None => Err(halt(
                Failure::Unhealthy,
                self.msg("upgrade-core-container-missing", &[]),
            )),
        }
    }

    async fn local_image_id(&self, image: &str) -> Result<String, Halt> {
        let info = self.host.image(image).await.map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-inspect-image-failed",
                    &[("image", image.into()), ("error", e.to_string().into())],
                ),
            )
        })?;
        info.map(|info| info.id).ok_or_else(|| {
            halt(
                Failure::Unhealthy,
                self.msg("upgrade-no-image", &[("image", image.into())]),
            )
        })
    }

    async fn containers(&self) -> Result<Vec<ServiceContainer>, Halt> {
        self.host.project_containers(PROJECT).await.map_err(|e| {
            halt(
                Failure::Upstream,
                self.msg(
                    "upgrade-containers-failed",
                    &[("error", e.to_string().into())],
                ),
            )
        })
    }

    async fn observing(&mut self) -> Result<(), Halt> {
        let limit = self.state.phase_limit_at();
        if self.resumed {
            let left = limit.saturating_sub(self.host.now());
            if left == 0 {
                return Err(halt(
                    Failure::TimedOut,
                    self.msg("upgrade-observe-timed-out", &[]),
                ));
            }
            self.up(left).await?;
        }
        let baseline = Baseline::of(&self.containers().await?);
        let until = self.host.now() + self.observe.as_secs();
        loop {
            if let Some(found) = baseline.problem(&self.containers().await?, &self.langs) {
                return Err(halt(Failure::Crashed, found));
            }
            if self.host.now() >= until {
                break;
            }
            self.host.sleep(POLL).await;
        }
        self.finish(Outcome::Completed, None)?;
        Ok(())
    }

    async fn rolling_back(&mut self) -> Result<(), Halt> {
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

    /// 只留这一次的备份、当前用的和回滚要用的镜像。删不掉不影响升级的结果。
    async fn clean_up_after_completed(&self) {
        let dir = self.state.backup_dir.as_deref();
        if let Err(e) = backup::remove_others(&self.layout, dir) {
            tracing::warn!(error = %format!("{e:#}"), "清理旧备份失败");
        }
        let current = self.current_images().await;
        for image in &self.state.stale_images {
            if !current.contains(image)
                && !self.state.rollback_images.contains(image)
                && let Err(e) = self.host.remove_image(image).await
            {
                tracing::warn!(%image, error = %e, "删除旧镜像失败");
            }
        }
    }

    async fn current_images(&self) -> Vec<String> {
        match self.host.project_containers(PROJECT).await {
            Ok(containers) => containers.into_iter().map(|c| c.image).collect(),
            Err(e) => {
                tracing::warn!(error = %e, "查系统服务的容器失败");
                Vec::new()
            }
        }
    }
}
