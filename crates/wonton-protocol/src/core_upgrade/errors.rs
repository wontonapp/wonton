use serde::{Deserialize, Serialize};

/// 和升级有关的操作失败了。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeProblem {
    pub reason: CoreUpgradeFailure,
    /// 给主人看的说明，放在详情里：带上镜像、服务的名字或者上游的原话。
    pub message: String,
}

/// 失败的原因，壳据此提示主人下一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum CoreUpgradeFailure {
    /// 连不上家里的服务器。
    TransportUnavailable,
    /// 家里的服务器不认这台设备，或者不让它做这件事。
    Unauthorized,
    /// 渠道上的版本在主人确认之后变了：要重新确认。
    Changed,
    /// 新版本还没下载好。
    NotReady,
    /// 已经在升级了。
    Busy,
    /// 已经开始动东西了，不能取消。
    TooLate,
    /// 连不上镜像仓库，或者仓库里没有这个镜像。
    RegistryUnavailable,
    /// 磁盘不够。
    NoSpace,
    /// 新镜像的 `init` 拒绝了或者失败了，比如要先升到某个版本。
    InitFailed,
    /// 新版本没通过健康检查。
    Unhealthy,
    /// 新版本过了健康检查，观察期里崩了。
    Crashed,
    /// 超过了时限。
    TimedOut,
    /// 升级器不在了，或者反复崩溃。
    UpdaterFailed,
    /// Docker 出错了。
    Upstream,
    /// App 和家里服务器的版本对不上，有一边要更新。
    Protocol,
    #[serde(other)]
    Other,
}
