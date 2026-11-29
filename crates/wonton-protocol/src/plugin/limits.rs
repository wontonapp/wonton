use serde::{Deserialize, Serialize};

/// 主人给插件定的资源上限，对它的每个服务生效（ADR-0037）。也是 `PUT /_wonton/api/plugins/{id}/limits` 的请求体。
/// 为空的项没调过，用 compose 写的或者默认值；请求里写空就恢复默认。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginLimits {
    /// 内存上限，字节。
    #[serde(default)]
    pub memory: Option<u64>,
    /// CPU 上限，百分比：`150` 是 1.5 个核。默认不限。
    #[serde(default)]
    pub cpu_percent: Option<u32>,
}
