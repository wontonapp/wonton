use serde::{Deserialize, Serialize};

use super::errors::CoreUpgradeProblem;
use super::version::{CoreUpgradeTarget, CoreVersion};

/// 一次升级。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeRun {
    /// 这次升级的编号。
    pub id: String,
    pub from: CoreVersion,
    pub to: CoreUpgradeTarget,
    pub state: CoreUpgradeRunState,
}

/// 升级的进展和结果。名字和状态文件里的结果一一对应，含义见 ADR-0025 的“步骤”。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CoreUpgradeRunState {
    InProgress {
        phase: CoreUpgradePhase,
        /// 到回滚结束的最长剩余秒数（各阶段上限加余量）。连接断了以后，客户端核心最多等这么久才显示“不确定”。
        remaining_secs: u64,
    },
    /// 升级成功。
    Completed,
    /// 没升级成，退回了旧版本。
    RolledBack { problem: CoreUpgradeProblem },
    /// 没升级成，什么都没动。
    Failed { problem: CoreUpgradeProblem },
    /// 主人取消了，什么都没动。
    Canceled,
    /// 回滚也失败了，系统的状态说不清。
    RollbackFailed { problem: CoreUpgradeProblem },
    /// 不可逆的版本失败了，停在新版本上，没有自动回滚。
    Unresolved { problem: CoreUpgradeProblem },
    /// 升级器不在了，说不清做到哪一步。
    Unknown { problem: CoreUpgradeProblem },
    /// 比这个 App 新的核心给的结果：按“不确定”算，不算成功。
    #[serde(other)]
    Other,
}

/// 升级做到哪一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum CoreUpgradePhase {
    /// 拉镜像。什么都没动，还能取消。
    Pulling,
    BackingUp,
    Switching,
    Starting,
    /// 过了健康检查，再观察几分钟。
    Observing,
    RollingBack,
    #[serde(other)]
    Other,
}
