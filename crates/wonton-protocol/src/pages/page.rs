use serde::{Deserialize, Serialize};

use super::TabLayout;
use crate::{PluginIcon, PluginImage};

/// 一个页面，壳按它显示胶囊、状态页和网页容器。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TabPage {
    pub title: String,
    pub icon: TabIcon,
    /// 页面的完整地址；插件列表还没读到时为空。
    pub url: Option<String>,
    pub layout: TabLayout,
    pub state: TabState,
    /// 页面要重新加载的计数：变了壳就重新加载（重试、升级完、连上后）。
    pub reload: u64,
    /// 这个页面不在 App 里加载，交给系统浏览器：它要跨源隔离，这个平台的 WebView 给不了（ADR-0033）。
    /// 壳用 `ClientCore::plugin_browser_url` 换浏览器打开的地址。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = false))]
    pub opens_in_browser: bool,
    /// 壳不加载网页，画这个原生界面（ADR-0113 第 8 节）。网页还在 `url`，胶囊菜单里的“网页版”打开它
    /// （同一插件的 `TabRef::PluginPath`，路径 `/`）。`None` 或壳不认识的 `Other` 照旧加载网页。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub native: Option<NativePage>,
}

/// 代替网页的原生界面。核心按插件声明的标准给，不认插件名：音乐看 `provides.media_source.browse`，
/// 影视看 `catalog`，相册看 `library`。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum NativePage {
    Music,
    Video,
    Photos,
    /// 新版本核心加的原生页，原值留着；壳不认识，照旧加载网页。
    Other(String),
}

crate::media::known_or_other!(NativePage {
    Music => "music",
    Video => "video",
    Photos => "photos",
});

/// 页面的图标。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TabIcon {
    /// 清单 `tabs` 的单色图标，壳上色。
    Monochrome {
        icon: PluginImage,
        selected: Option<PluginImage>,
    },
    /// 没声明 `tabs` 的插件用自己的彩色图标，圆角方形显示，不上色；没有图标时壳画占位。
    Plugin { icon: Option<PluginIcon> },
}

/// 页面容器显示什么。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TabState {
    /// 插件列表还没读到：骨架。
    Loading,
    /// 加载页面。
    Ready,
    /// 骨架加"正在启动…"。
    Starting,
    /// 插件已停止；壳显示"已停止"。
    Stopped,
    /// 已加载的留着，顶部提示。
    Upgrading,
    Uninstalling,
    /// "xx 出了问题"；`reason` 是核心写的原因，详情页也显示。
    Failed {
        reason: String,
    },
    /// 新版本不再提供这个页面。
    PageRemoved,
    /// 页面打不开。`status` 是 HTTP 状态码，没拿到响应时为空；`details` 是核心按 App 语言写的
    /// "详情"原文（出错页默认收起的那段，错误码收在里面），壳有这行就不再自己拼。
    LoadFailed {
        failure: TabLoadFailure,
        status: Option<u16>,
        #[serde(default)]
        details: Option<String>,
    },
    /// 核心给的插件状态这个 App 不认识，不知道页面能不能用。
    #[serde(other)]
    Unknown,
}

/// 页面打不开的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum TabLoadFailure {
    /// 连不上家里的服务器。
    Transport,
    /// 插件还没就绪。
    PluginNotReady,
    /// 插件的网页出错。
    Upstream,
}
