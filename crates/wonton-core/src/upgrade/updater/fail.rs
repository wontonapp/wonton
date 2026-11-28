//! 这一步没走下去的原因，以及各阶段失败后往哪走（ADR-0025 “步骤”那张表的最后一列）。
use std::time::Duration;

use wonton_protocol::{
    CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase, CoreUpgradeProblem,
};

use super::super::state::{Outcome, problem};
use super::UP_WAIT;
use super::Updater;

/// 这一步没走下去的原因。
pub(super) enum Halt {
    Problem(CoreUpgradeProblem),
    Canceled,
    /// 写不了状态文件这样的错误：结果也写不下来，退出，等 Docker 把升级器拉起来再试。
    Fatal(anyhow::Error),
}

impl From<anyhow::Error> for Halt {
    fn from(e: anyhow::Error) -> Self {
        Self::Fatal(e)
    }
}

impl From<CoreUpgradeProblem> for Halt {
    fn from(p: CoreUpgradeProblem) -> Self {
        Self::Problem(p)
    }
}

pub(super) fn halt(reason: Failure, message: impl Into<String>) -> Halt {
    Halt::Problem(problem(reason, message))
}

impl Updater<'_> {
    /// 这个阶段失败或超时了（ADR-0025 “步骤”那张表的最后一列）。
    pub(super) async fn handle(&mut self, failure: CoreUpgradeProblem) -> anyhow::Result<()> {
        tracing::error!(phase = ?self.state.phase, reason = ?failure.reason, message = %failure.message, "升级这一步失败了");
        match self.state.phase {
            Phase::Pulling => self.finish(Outcome::Failed, Some(failure)),
            Phase::BackingUp => self.undo_backing_up(failure).await,
            Phase::Switching => self.start_rollback(failure),
            // 迁移可能已经开始了：把旧版本配到迁移过的数据上只会更糟。
            Phase::Starting | Phase::Observing if self.state.is_irreversible() => {
                self.finish(Outcome::Unresolved, Some(failure))
            }
            Phase::Starting | Phase::Observing => self.start_rollback(failure),
            Phase::RollingBack => {
                let failure = match self.state.problem.take() {
                    Some(first) => problem(
                        failure.reason,
                        self.msg(
                            "upgrade-rollback-cause",
                            &[
                                ("message", failure.message.as_str().into()),
                                ("cause", first.message.as_str().into()),
                            ],
                        ),
                    ),
                    None => failure,
                };
                self.finish(Outcome::RollbackFailed, Some(failure))
            }
            Phase::Other => self.finish(Outcome::Unknown, Some(failure)),
        }
    }

    fn start_rollback(&mut self, failure: CoreUpgradeProblem) -> anyhow::Result<()> {
        self.state.problem = Some(failure);
        self.enter(Phase::RollingBack)
    }

    /// 什么都还没改，只是可能停了服务：启动回原样。起不来就是真的坏了，不能说“什么都没动”。
    async fn undo_backing_up(&mut self, failure: CoreUpgradeProblem) -> anyhow::Result<()> {
        let wait = Duration::from_secs(UP_WAIT);
        match self.host.compose_up(&self.layout.install_dir, wait).await {
            Ok(()) => self.finish(Outcome::Failed, Some(failure)),
            Err(e) => {
                let message = self.msg(
                    "upgrade-restore-also-failed",
                    &[
                        ("message", failure.message.as_str().into()),
                        ("error", e.to_string().into()),
                    ],
                );
                self.finish(
                    Outcome::RollbackFailed,
                    Some(problem(failure.reason, message)),
                )
            }
        }
    }
}
