use serde::{Deserialize, Serialize};

use super::{
    InstallFailure, InstallProgress, PluginIcon, PluginKind, PluginRuntime, PluginTrust,
    PluginWidget, PluginWriter, StoreProblem, UpgradeOffer,
};
use crate::{CardLine, PluginChat, PluginTab};

/// `GET /_wonton/api/plugins` 的响应。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct InstalledPlugins {
    /// 系统插件在前，其余按安装的先后。
    pub plugins: Vec<InstalledPlugin>,
    /// 检查新版本没成功的原因（如连不上 GitHub），这时升级提示可能不全；刚检查过时为空。
    pub upgrade_check: Option<StoreProblem>,
}

/// 一个已安装的插件：主屏和已安装列表里的一项。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct InstalledPlugin {
    pub id: String,
    pub title: String,
    /// 清单的 `subtitle`：标题下面的一句用途；清单没写或旧核心不给时为空。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub subtitle: Option<String>,
    /// 一句话说明（清单的 `description`）。
    pub summary: String,
    pub version: String,
    /// 插件内容变化时随之变化，仅用于比较相等。
    pub revision: String,
    pub kind: PluginKind,
    #[serde(default)]
    pub runtime: PluginRuntime,
    /// 没有图标时为空，壳画占位图标。
    pub icon: Option<PluginIcon>,
    pub trust: PluginTrust,
    /// 安装来源，如 `github:owner/repo@v1.2.0`；上传的和预装的为空。
    pub source: Option<String>,
    /// 核心能核实的提供方，如 `github.com/owner/repo`；上传的和预装的插件为空。清单里的 `author` 是作者自己写的，要分开显示。
    pub provider: Option<String>,
    /// 经第三方索引装的插件是索引的主机，如 `example.com`：装哪个提交由它决定。
    pub via_index: Option<String>,
    /// Agent 写的插件是写它的 Agent。主人用文件升级或卸载后为空，这个插件不再归 Agent。
    #[serde(default)]
    pub written_by: Option<PluginWriter>,
    pub status: PluginState,
    /// 插件网页的地址，点开就是整页的应用；没有网页时为空。
    pub web_url: Option<String>,
    /// `runtime` 是 [`PluginRuntime::Link`] 时的外部网页地址，壳用系统的 App 内浏览器打开，页面
    /// 不给任何和 App 通信的桥（ADR-0080）；其他形态为空。
    #[serde(default)]
    pub link_url: Option<String>,
    /// 清单 `webui` 声明了页面要跨源隔离。WebView 给不了时，客户端核心让页面在系统浏览器里打开（`TabPage.opens_in_browser`）。
    #[serde(default)]
    pub cross_origin_isolated: bool,
    /// 清单声明了 `mcp`：Bot 能调它的工具，胶囊菜单里才有“我来操作”。
    #[serde(default)]
    pub declares_tools: bool,
    /// 插件声明的页面（清单 `tabs`）。
    #[serde(default)]
    pub tabs: Vec<PluginTab>,
    /// 插件的 Bot 在聊天页上的声明（ADR-0060）；没有 Bot 的插件为空。
    #[serde(default)]
    pub chat: Option<PluginChat>,
    /// 这台设备的人在这个插件里的 Bot（Matrix 用户 ID）：Agent 插件点开就是和它的私聊。
    pub bot_user_id: Option<String>,
    /// 这个默认 Bot 是共享 Bot（全家共用），不是某个人的私人 Bot。
    #[serde(default)]
    pub bot_shared: bool,
    /// 这个默认 Bot 开着危险模式（ADR-0091）。
    #[serde(default)]
    pub bot_danger: bool,
    /// 主人现在能改这个 Bot 的危险模式：只有归属人的私人 Bot 能开。
    #[serde(default)]
    pub bot_danger_can_toggle: bool,
    /// 默认 Bot 身份的当前投影；未提供时也表示未知，不代表房间发送资格。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub default_bot_visibility: Option<crate::DefaultBotVisibility>,
    /// 能升级到的版本；没有新版本时为空。
    pub upgrade: Option<UpgradeOffer>,
    /// 主人能卸载它；系统插件不能。
    pub removable: bool,
    /// 要主人知道的情况，如“这个版本的 tag 被作者改到了别的提交”；按顺序显示，`emphasis` 的醒目显示。
    pub notices: Vec<CardLine>,
    /// 现在开着的最高级可选权限（ADR-0057），如 `docker.socket`：列表里据此带醒目标志，没有时为空。
    #[serde(default)]
    pub enabled_root_permissions: Vec<String>,
    /// 正在安装或升级时做到了哪一步；其余状态和还没开始部署时为空。
    #[serde(default)]
    pub install_progress: Option<InstallProgress>,
    /// 上次安装失败的结果；仅保留到重试、卸载或核心重启，不代表插件已安装。
    #[serde(default)]
    pub install_failure: Option<InstallFailure>,
    /// 清单 `tunnel.ports` 的端口和协议：App 在 `127.0.0.1` 上同号映射这些端口。只给 App 要的两项，不带清单校验用的
    /// `deny_unknown_fields`：新核心给端口项加字段时旧 App 照样读得懂列表。
    #[serde(default)]
    pub tunnel_ports: Vec<crate::MappedPort>,
    /// 清单 `provides.media_source.browse`：客户端核心能直接按这个标准浏览它的库，点开进原生界面，网页放进
    /// “更多”（ADR-0113）；没声明时为空。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub media_browse: Option<crate::media::MediaBrowse>,
    /// 清单声明了 `matrix_widget`：网页能在房间里作为 Matrix widget 打开（ADR-0096）。
    #[serde(default)]
    pub matrix_widget: Option<PluginWidget>,
}

/// 插件的状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PluginState {
    Installing,
    Running {
        health: PluginHealth,
    },
    /// 装着，但清单里必填的用户填写密钥还没填（ADR-0064）：网页照常，MCP 工具报未就绪并点名缺哪项。
    /// 填齐后核心重建容器，回到 `running`。
    NeedsConfiguration,
    /// 所有常驻服务的容器都已退出或尚未启动，不包括一次性服务。
    Stopped,
    Upgrading,
    /// 异常：部分容器未运行、健康检查没过、和清单不符等；`reason` 是核心写的原因。
    Degraded {
        reason: String,
    },
    Uninstalling,
    /// 比这个 App 新的核心给的状态。
    #[serde(other)]
    Unknown,
}

/// 运行中的插件最近一次健康检查的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum PluginHealth {
    /// 每个长期运行的服务都有健康检查，而且都通过了。
    Healthy,
    /// 只知道在运行：有服务没有健康检查，或者核心启动后还没检查完。
    #[serde(other)]
    Unknown,
}
