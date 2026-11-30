use serde::{Deserialize, Serialize};

use crate::PluginImage;

/// 插件声明的一个页面（清单 `tabs` 的一项）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginTab {
    /// 插件内唯一，插件升级后靠它认出加进过我的应用的页面。
    pub id: String,
    pub title: String,
    /// 单色图标：只有透明通道有意义，颜色由壳上。
    pub icon: PluginImage,
    pub icon_selected: Option<PluginImage>,
    /// `webui` 下的路径，以 `/` 开头。
    pub path: String,
    pub layout: TabLayout,
}

/// 页面躲不躲系统状态栏。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum TabLayout {
    /// 从状态栏下沿开始：现成应用不会被挡。状态栏那一条是 App 的底色。
    #[default]
    Inset,
    /// 铺满屏幕，从状态栏下滚过去，作者用 `--wonton-inset-*` 留出位置。
    EdgeToEdge,
    /// 比这个 App 新的核心给的取值，按 `Inset` 显示。
    #[serde(other)]
    Other,
}
