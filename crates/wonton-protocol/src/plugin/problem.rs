use serde::{Deserialize, Serialize};

use super::SettingsProblem;

/// 和插件有关的操作失败了。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginProblem {
    pub reason: PluginFailure,
    /// 核心写的说明，壳原样显示。
    pub message: String,
    /// “服务器太旧”时要的最低服务器版本；别的类别和不知道时为空。
    #[serde(default)]
    pub min_version: Option<String>,
    /// 设置校验失败的明细（ADR-0077）：壳按字段标红、按类别写文字。别的类别和没有明细时为空。
    #[serde(default)]
    pub settings: Option<SettingsProblem>,
}

/// 失败的原因，壳据此提示主人下一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum PluginFailure {
    /// 连不上家里的服务器。
    TransportUnavailable,
    /// 还没配对家里的服务器：先配对再试，不是连接失败。
    NotPaired,
    /// 家里的服务器不认这台设备，或者不让它做这件事。
    Unauthorized,
    /// 家里的服务器连不上插件的来源（如 GitHub）。
    SourceUnavailable,
    /// 来源里没有这个插件或版本，或者没装这个插件。
    NotFound,
    /// 插件包在预览之后变了：要重新预览、重新确认。
    Changed,
    /// 核心不支持：需要的权限、宿主架构、比核心新的规范版本等。
    Unsupported,
    /// 已经装了，或者正在装、正在升级、正在卸载。
    Conflict,
    /// 还有在用的插件 `requires` 这个插件提供的能力，又没有别的提供方能接上（ADR-0053）：
    /// 依赖方在 [`crate::PluginTask::dependents`]，可以一起卸载或先停掉它们。
    InUse,
    /// 插件包不合法。
    Invalid,
    /// 选择的设备在这台主机上不可用。
    DeviceUnavailable,
    /// 家里的服务器选不出局域网地址，申请了 `network.lan` 的插件装不上：要主人在局域网设置里选网卡或地址。
    LanUnavailable,
    /// 插件要开的局域网端口被宿主上的别的容器或程序占着：要主人停掉占着它的那个再试。
    LanPortTaken,
    /// 家里的服务器正在升级，升级结束前不能动插件（ADR-0025）。
    CoreUpgrading,
    /// 主人配的代理连不上或者拒绝了，出网插件装不上：要主人在代理设置里改地址，或者修好代理（ADR-0023）。
    EgressProxyUnavailable,
    /// 出网插件或者它的出口容器还没就绪，预装和安装都挡住了：等它起来，不用改设置（#681）。
    EgressProxyWaiting,
    /// 连不上远端 MCP 服务器：DNS、TLS、超时、拒连（ADR-0066）。
    RemoteUnavailable,
    /// 远端 MCP 服务器回 5xx 或者说了连接器听不懂的话（ADR-0066）。
    RemoteError,
    /// 家里的服务器上出错了：Docker、身份提供方、Matrix、模型网关没就绪，或者插件没通过健康检查。
    Upstream,
    /// 等到健康门的时限，服务还在启动：不是探针判失败，宿主空下来后重试通常就过（issue #682）。
    TimedOut,
    /// 设置值没通过 Schema（ADR-0077），明细在 [`PluginProblem::settings`]。
    SettingsInvalid,
    /// 插件包的设置 Schema 自己不合格（ADR-0077），明细在 [`PluginProblem::settings`]。
    SettingsSchemaInvalid,
    /// 这台服务器读不出这个应用的安装记录：卸载（可以保留数据）后重新安装。
    RecordUnusable,
    /// App 和家里服务器的版本对不上，有一边要更新。
    Protocol,
    /// 服务器比 App 旧，还没有这个接口（[`crate::minimum_server_version`]）：升级服务器后可用。
    /// 服务器不旧却回 404 时不归这一类。
    ServerTooOld,
}
