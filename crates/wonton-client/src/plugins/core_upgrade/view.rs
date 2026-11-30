use wonton_l10n::l10n;
use wonton_protocol::{
    CoreUpgradeCheck, CoreUpgradeCompat, CoreUpgradeCompatCategory, CoreUpgradeCompatDetail,
    CoreUpgradeFailure, CoreUpgradeOffer, CoreUpgradePhase, CoreUpgradeProblem, CoreUpgradeRun,
    CoreUpgradeRunState, CoreUpgradeStage, CoreUpgradeStatus, CoreUpgradeViewModel,
};

use super::local::UpgradeLocal;
use crate::l10n::{CATALOG, language};

impl UpgradeLocal {
    pub(super) fn view(&self, now_ms: u64) -> CoreUpgradeViewModel {
        let offer = match self.status.as_ref().map(|status| &status.check) {
            Some(CoreUpgradeCheck::Ready { offer })
                if !self.requesting && self.running_run().is_none() =>
            {
                Some(offer.clone())
            }
            _ => None,
        };
        let compat_details = offer.as_ref().map(compat_details).unwrap_or_default();
        CoreUpgradeViewModel {
            status: self.status.clone(),
            stage: self.stage(now_ms),
            offer_skipped: offer
                .as_ref()
                .is_some_and(|offer| self.skipped.as_ref() == Some(&offer.digest)),
            offer,
            compat_details,
            refreshing: self.manual && self.follow_ups > 0,
            problem: self.problem.clone(),
        }
    }

    pub(super) fn stage(&self, now_ms: u64) -> CoreUpgradeStage {
        if self.requesting {
            return CoreUpgradeStage::Requesting;
        }
        let Some(status) = &self.status else {
            return CoreUpgradeStage::Idle;
        };
        let Some(run) = &status.run else {
            return CoreUpgradeStage::Idle;
        };
        match &run.state {
            CoreUpgradeRunState::InProgress { phase, .. } if !self.unreachable => {
                CoreUpgradeStage::InProgress {
                    phase: *phase,
                    can_cancel: *phase == CoreUpgradePhase::Pulling
                        && self.cancel_sent.as_ref() != Some(&run.id),
                }
            }
            CoreUpgradeRunState::InProgress { .. } if now_ms < self.deadline_ms => {
                CoreUpgradeStage::Reconnecting
            }
            CoreUpgradeRunState::InProgress { .. } => CoreUpgradeStage::Uncertain {
                problem: timed_out(run),
            },
            CoreUpgradeRunState::Completed => completed(status, run),
            CoreUpgradeRunState::RolledBack { problem } => CoreUpgradeStage::RolledBack {
                to: run.from.clone(),
                problem: problem.clone(),
            },
            CoreUpgradeRunState::Failed { problem } => CoreUpgradeStage::Failed {
                problem: problem.clone(),
            },
            CoreUpgradeRunState::Canceled => CoreUpgradeStage::Canceled,
            CoreUpgradeRunState::RollbackFailed { problem }
            | CoreUpgradeRunState::Unresolved { problem }
            | CoreUpgradeRunState::Unknown { problem } => CoreUpgradeStage::Uncertain {
                problem: problem.clone(),
            },
            CoreUpgradeRunState::Other => CoreUpgradeStage::Uncertain {
                problem: CoreUpgradeProblem {
                    reason: CoreUpgradeFailure::Protocol,
                    message: l10n!(CATALOG, language(), "plugins-core-upgrade-unrecognized"),
                },
            },
        }
    }
}

/// 核心说完成了，还要它正在运行的就是目标。
fn completed(status: &CoreUpgradeStatus, run: &CoreUpgradeRun) -> CoreUpgradeStage {
    if status.current.digest.as_deref() == Some(run.to.digest.as_str()) {
        return CoreUpgradeStage::Completed { to: run.to.clone() };
    }
    let running = status.current.digest.as_deref().map_or_else(
        || l10n!(CATALOG, language(), "plugins-core-upgrade-unknown-digest"),
        |digest| digest.to_owned(),
    );
    CoreUpgradeStage::Uncertain {
        problem: CoreUpgradeProblem {
            reason: CoreUpgradeFailure::Protocol,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-core-upgrade-completed-mismatch",
                running = running,
                target = run.to.digest.as_str()
            ),
        },
    }
}

fn timed_out(run: &CoreUpgradeRun) -> CoreUpgradeProblem {
    // 一条完整的话一条消息：有没有退回的线索是两句话，不拼半句。
    let message = match &run.from.digest {
        Some(digest) => l10n!(
            CATALOG,
            language(),
            "plugins-core-upgrade-timed-out-rollback",
            digest = digest
        ),
        None => l10n!(CATALOG, language(), "plugins-core-upgrade-timed-out"),
    };
    CoreUpgradeProblem {
        reason: CoreUpgradeFailure::TimedOut,
        message,
    }
}

/// 会新失效的插件各原因一行：客户端核心按 App 的语言写（ADR-0085），壳只渲染。
/// 没查、查了没有、查不成时不产生行。
fn compat_details(offer: &CoreUpgradeOffer) -> Vec<CoreUpgradeCompatDetail> {
    let CoreUpgradeOffer {
        compat: CoreUpgradeCompat::Breaking { plugins },
        ..
    } = offer
    else {
        return Vec::new();
    };
    plugins
        .iter()
        .map(|plugin| CoreUpgradeCompatDetail {
            id: plugin.id.clone(),
            lines: plugin
                .reasons
                .iter()
                .map(|reason| match reason.category {
                    CoreUpgradeCompatCategory::SpecUnsupported => l10n!(
                        CATALOG,
                        language(),
                        "plugins-core-upgrade-compat-spec",
                        raw = reason.raw.as_str()
                    ),
                    CoreUpgradeCompatCategory::UnknownFeature => l10n!(
                        CATALOG,
                        language(),
                        "plugins-core-upgrade-compat-feature",
                        raw = reason.raw.as_str()
                    ),
                    CoreUpgradeCompatCategory::CapabilityMissing => l10n!(
                        CATALOG,
                        language(),
                        "plugins-core-upgrade-compat-capability",
                        raw = reason.raw.as_str()
                    ),
                    CoreUpgradeCompatCategory::Other if reason.raw.is_empty() => {
                        l10n!(CATALOG, language(), "plugins-core-upgrade-compat-other")
                    }
                    CoreUpgradeCompatCategory::Other => l10n!(
                        CATALOG,
                        language(),
                        "plugins-core-upgrade-compat-other-raw",
                        raw = reason.raw.as_str()
                    ),
                })
                .collect(),
        })
        .collect()
}
