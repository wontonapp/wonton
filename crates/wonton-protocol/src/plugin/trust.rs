use serde::{Deserialize, Serialize};

/// 插件从哪里来，决定商店、确认页和已安装列表上的标签。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum PluginTrust {
    /// 官方索引里审核过的版本。
    Official,
    /// 没审核过、来自 GitHub 或第三方索引：社区列表里的，或者主人添加的来源里的。
    Community,
    /// 主人上传的插件包，也没审核过。
    Local,
    /// 随核心预装的系统插件，不能卸载。
    System,
    /// 比这个 App 新的核心给的来源，当作未审核显示。
    #[serde(other)]
    Unknown,
}
