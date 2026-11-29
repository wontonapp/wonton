use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use wonton_protocol::{
    CoreUpgradeCheck, CoreUpgradeFailure, CoreUpgradeProblem, CoreUpgradeRun, CoreUpgradeRunState,
    CoreUpgradeStatus,
};

/// 查新版本在核心的后台进行，`POST` 的回应里还是上次的结果。查到新版本时状态会变成下载中，接着盯；没变化时最多再取这么多次。
pub(super) const CHECK_FOLLOW_UPS: usize = 4;

/// 存在本机的部分。读不懂时当作没有：这台设备就和没看到过“升级中”的设备一样，只显示普通的连不上。
#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    /// 这些记录属于哪台服务器。
    pub(super) server: String,
    pub(super) watching: Option<Watching>,
    pub(super) skipped: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Watching {
    pub(super) status: CoreUpgradeStatus,
    /// 用墙上时钟：单调时钟在 App 重开后不算数，要的又正是被杀掉期间过去了多久。
    pub(super) deadline_ms: u64,
}

#[derive(Default)]
pub(crate) struct UpgradeLocal {
    pub(super) status: Option<CoreUpgradeStatus>,
    /// 最后一次看到“升级中”时，核心给的时限到什么时候。
    pub(super) deadline_ms: u64,
    /// 最后一次取状态失败了。
    pub(super) unreachable: bool,
    pub(super) requesting: bool,
    /// 已经为这次升级发过取消。
    pub(super) cancel_sent: Option<String>,
    pub(super) skipped: Option<String>,
    pub(super) problem: Option<CoreUpgradeProblem>,
    /// 还要再取几次，等后台的检查出结果。
    pub(super) follow_ups: usize,
    /// 这轮检查是主人点的，要转圈。
    pub(super) manual: bool,
    pub(super) polling: bool,
    /// 发起、取消和换服务器时加一：之前发出的请求，结果不再算数。
    pub(super) epoch: u64,
}

impl UpgradeLocal {
    /// 服务器最近报的运行版本；没取到过时为空。
    pub(crate) fn running_version(&self) -> Option<String> {
        self.status
            .as_ref()
            .and_then(|status| status.current.version.clone())
    }

    pub(super) fn running_run(&self) -> Option<&CoreUpgradeRun> {
        self.status
            .as_ref()
            .and_then(|status| status.run.as_ref())
            .filter(|run| matches!(run.state, CoreUpgradeRunState::InProgress { .. }))
    }

    /// 还要接着取状态。过了时限就停：请求会触发重连，不能一直连下去。之后打开升级页、回到前台或者隧道连上时再取。
    pub(super) fn live(&self, now_ms: u64) -> bool {
        if self.follow_ups > 0 {
            return true;
        }
        if self.running_run().is_some() {
            return !self.unreachable || now_ms < self.deadline_ms;
        }
        let checking = self.status.as_ref().is_some_and(|status| {
            matches!(
                status.check,
                CoreUpgradeCheck::NotChecked
                    | CoreUpgradeCheck::Checking
                    | CoreUpgradeCheck::Downloading { .. }
            )
        });
        checking && !self.unreachable
    }

    /// 取到了核心的报告。升级中的话记下时限，阶段变了才写文件：每次轮询都写没有必要，同一阶段的时限也不变。
    pub(super) fn accept(&mut self, status: CoreUpgradeStatus, now_ms: u64) -> bool {
        let phase_of = |local: &Self| match local.running_run().map(|run| (&run.id, &run.state)) {
            Some((id, CoreUpgradeRunState::InProgress { phase, .. })) => Some((id.clone(), *phase)),
            _ => None,
        };
        let before = phase_of(self);
        self.status = Some(status);
        self.unreachable = false;
        self.problem = None;
        if let Some(run) = self.running_run()
            && let CoreUpgradeRunState::InProgress { remaining_secs, .. } = run.state
        {
            self.deadline_ms = now_ms.saturating_add(remaining_secs.saturating_mul(1000));
        }
        before != phase_of(self)
    }

    /// 取状态失败了。盯着升级时连接断开是预料之中的，由 `stage` 说明，不另外报问题。
    pub(super) fn reject(&mut self, problem: CoreUpgradeProblem) {
        self.unreachable = true;
        self.follow_ups = 0;
        let expected = self.running_run().is_some()
            && problem.reason == CoreUpgradeFailure::TransportUnavailable;
        self.problem = (!expected).then_some(problem);
    }

    pub(super) fn saved(&self, server: String) -> Saved {
        Saved {
            server,
            watching: self
                .running_run()
                .is_some()
                .then(|| self.status.clone())
                .flatten()
                .map(|status| Watching {
                    status,
                    deadline_ms: self.deadline_ms,
                }),
            skipped: self.skipped.clone(),
        }
    }
}

pub(super) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0))
}
