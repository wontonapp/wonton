use serde::{Deserialize, Serialize};

use super::check::CoreUpgradeOffer;
use super::compat::CoreUpgradeCompatDetail;
use super::errors::CoreUpgradeProblem;
use super::run::CoreUpgradePhase;
use super::status::CoreUpgradeStatus;
use super::version::{CoreUpgradeTarget, CoreVersion};

/// 客户端核心给壳的升级页。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeViewModel {
    /// 最后一次从家里的服务器取到的状态；还没取到过时为空。
    pub status: Option<CoreUpgradeStatus>,
    /// 壳显示什么。只有这里说 [`CoreUpgradeStage::Completed`] 才算升级成功。
    pub stage: CoreUpgradeStage,
    /// 现在能升级到的版本。在升级时为空，这时 `status.check` 还是发起前的结果。
    pub offer: Option<CoreUpgradeOffer>,
    /// 会新失效的插件各原因一行（客户端核心按 App 的语言写好，壳只渲染）。
    /// 没查、查了没有、查不成时为空。
    #[serde(default)]
    pub compat_details: Vec<CoreUpgradeCompatDetail>,
    /// 主人在这台设备上跳过了 `offer` 这个版本：不再提示，想升还能升。渠道上出了别的版本时重新提示。
    pub offer_skipped: bool,
    /// 主人点了“检查”，结果还没出来。
    pub refreshing: bool,
    /// 最近一次操作失败的原因，这时 `status` 是上次取到的；下一次操作成功后清空。
    pub problem: Option<CoreUpgradeProblem>,
}

impl CoreUpgradeViewModel {
    /// 有新版本，主人在这台设备上没跳过：设置和底栏上画角标。
    pub fn is_prompting(&self) -> bool {
        self.offer.is_some() && !self.offer_skipped
    }
}

/// 升级走到哪了，ADR-0025 的“App 显示”。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum CoreUpgradeStage {
    /// 没有在升级，也没有上次升级的结果。
    #[default]
    Idle,
    /// 主人点了升级，请求还没得到回应。
    Requesting,
    InProgress {
        phase: CoreUpgradePhase,
        /// 现在点“取消”有用：还在拉镜像，取消请求也还没发出去。
        can_cancel: bool,
    },
    /// 最后一次看到的是升级中，连接断了，还没超过核心给的时限。核心重启时会这样。
    Reconnecting,
    /// 说不清结果：超过了时限，或者核心这样报告。连接恢复后，核心的报告会替换它。
    Uncertain {
        problem: CoreUpgradeProblem,
    },
    Completed {
        to: CoreUpgradeTarget,
    },
    RolledBack {
        to: CoreVersion,
        problem: CoreUpgradeProblem,
    },
    Failed {
        problem: CoreUpgradeProblem,
    },
    Canceled,
}
