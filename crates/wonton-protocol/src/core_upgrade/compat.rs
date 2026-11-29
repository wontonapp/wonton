use serde::{Deserialize, Serialize};

use super::errors::CoreUpgradeProblem;

/// 目标版本下已装插件的兼容性（ADR-0085）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CoreUpgradeCompat {
    /// 没查：核心没实现这个检查，或目标镜像太老、没有 compat 子命令。
    #[default]
    Unavailable,
    /// 查了，没有会新失效的已装插件。
    Ok,
    /// 查了，这些已装插件在目标版本下会被标异常。
    Breaking {
        /// 现在装着、读得懂，目标版本读不懂的插件。
        plugins: Vec<CoreUpgradeBreakingPlugin>,
    },
    /// 查了但没查成：容器没起来、命令超时、输出读不懂。附原因。
    Failed { problem: CoreUpgradeProblem },
    /// 比这个 App 新的核心给的状态。
    #[serde(other)]
    Other,
}

/// 目标版本读不懂的一份已装插件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeBreakingPlugin {
    pub id: String,
    pub reasons: Vec<CoreUpgradeBreakingReason>,
}

/// 目标版本读不懂的一项：壳按 `category` 挑文字，`raw` 原样进详情（ADR-0043）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeBreakingReason {
    pub category: CoreUpgradeCompatCategory,
    /// 清单里的原值：`spec` 的值、字段路径（如 `x-wonton.tabs`）、权限名、能力名、变量名。
    pub raw: String,
}

/// 一份会失效的插件的详情：客户端核心按 App 的语言把每个原因写成一行（ADR-0085 的
/// "详情由客户端核心按 App 的语言写"），壳只渲染。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeCompatDetail {
    pub id: String,
    pub lines: Vec<String>,
}

/// 会失效的原因类别，共四个（ADR-0085）。未来核心加了类别时落到 [`CoreUpgradeCompatCategory::Other`]，
/// 按“查不了”显示，不伪装成没有问题。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum CoreUpgradeCompatCategory {
    /// 清单的 `spec` 超过目标核心支持的上限。
    SpecUnsupported,
    /// 字段或权限不认识。
    UnknownFeature,
    /// 能力名不在目标核心的能力表里，也不是合法的 `x-` 第三方名字。
    CapabilityMissing,
    /// 渲染不过（引用了不再注入的变量、运行时不支持等），或这个 App 不认识的类别（含未来核心加的）。
    #[serde(other)]
    Other,
}
