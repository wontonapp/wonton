use std::time::{Duration, Instant};

use wonton_l10n::Lang;
use wonton_protocol::PairingStage;

use super::text::PairingText;

pub(super) const PAIR_WATCH_GRACE: Duration = Duration::from_secs(5);
/// 绑定 iroh endpoint 的时限和最多试几次：和建连的绑定一样，卡死的那种换一次新的绑定，不再等它。
pub(super) const PAIR_BIND_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const PAIR_BIND_ATTEMPTS: u32 = 2;

/// 进度心跳的间隔：壳的“还在连接”和取消按它出现，不用更细。
pub(super) const PAIR_TICK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct PairingState {
    pub(super) progress: Option<PairingProgress>,
    pub(super) text: Option<PairingText>,
    pub(super) language: Option<Lang>,
}

/// 正在进行的配对从什么时候开始、到了哪一步。只存事实；反映进 ViewModel 的是进度心跳。
#[derive(Clone, Debug)]
pub(crate) struct PairingProgress {
    pub(crate) started: Instant,
    pub(crate) stage: PairingStage,
}

/// 配对没有结果就结束的两种情况。
#[derive(Debug)]
pub(super) enum Abandoned {
    /// 过了看门时限还没结果；带的是看门时限，报给人看。
    Timeout(Duration),
    /// 任务没留下结果就没了：panic，或者运行时停了。
    Ended,
}
