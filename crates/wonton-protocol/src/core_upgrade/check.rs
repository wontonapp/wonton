use serde::{Deserialize, Serialize};

use super::compat::CoreUpgradeCompat;
use super::errors::CoreUpgradeProblem;

/// 渠道上有没有新版本。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CoreUpgradeCheck {
    /// 这个核心不是正式安装的，不能一键升级。
    NotInstalled,
    /// 这次安装固定在一个 digest 上，不跟渠道。
    Pinned,
    /// 启动后还没查过。
    NotChecked,
    /// 第一次查，还没有结果。复查期间保留上次的结果，不变成这个，否则确认页上的新版本会消失。
    Checking,
    /// 已经是渠道上的最新版。
    UpToDate,
    /// 渠道上有新的 digest，正在下载。下载好才知道版本号。
    Downloading {
        digest: String,
        /// 已经下载的字节数和总字节数。还没拿到各层大小时为空。
        progress: Option<CoreUpgradeProgress>,
    },
    /// 新版本下载好了，可以升级。
    Ready { offer: CoreUpgradeOffer },
    /// 渠道上有新的 digest，但没下载下来：拉不到，或者磁盘不够。主人可以再查一次。
    DownloadFailed {
        digest: String,
        problem: CoreUpgradeProblem,
    },
    /// 没查成：连不上镜像仓库，或者渠道的 tag 不存在。
    Failed { problem: CoreUpgradeProblem },
    /// 比这个 App 新的核心给的状态。
    #[serde(other)]
    Other,
}

/// 下载进展。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeProgress {
    pub done_bytes: u64,
    pub total_bytes: u64,
}

/// 可以升级到的版本。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeOffer {
    /// 发起升级时带回去。
    pub digest: String,
    pub version: Option<String>,
    /// 这次升级会迁移、之后退不回去的卷，如 `tuwunel`（ADR-0025 的“不可逆的版本”）。不为空时确认页要醒目提示。
    pub migrates: Vec<String>,
    /// 目标版本下已装插件的兼容性（ADR-0085）。旧核心没有这个字段＝没查过，按 [`CoreUpgradeCompat::Unavailable`] 处理，
    /// 不等于“没有会坏的”。
    #[serde(default)]
    pub compat: CoreUpgradeCompat,
}
