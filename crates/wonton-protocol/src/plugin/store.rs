//! 一键安装、一键升级（ADR-0017）的接口：可更新的应用和核心决定要确认的操作。

use serde::{Deserialize, Serialize};

use super::{InstallPreview, PluginAuthor, PluginIcon, PluginKind, PluginTrust, SecurityTier};

/// 一个有新版本可升级的应用（ADR-0017）：核心查到新版本的，加上商店里版本号和装着的不一样的。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdatablePlugin {
    pub plugin_id: String,
    pub title: String,
    /// 升级到的版本。
    pub version: String,
    /// 没有时壳画占位。
    pub icon: Option<PluginIcon>,
}

/// 核心取好预览、要主人拿主意的一键安装或升级（[`crate::PluginAction::InstallNow`] 一类）：预览已经取好，
/// 确认页不再重新取；主人在确认页上改的（可选权限、密钥、设备）跟着预览原样交回。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StoreConfirmation {
    /// 装新应用。
    Install { preview: InstallPreview },
    /// 升级装着的应用。
    Upgrade { preview: InstallPreview },
}

/// 本设备发起的一批更新；结果保留到主人清除，不写入磁盘。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreUpdateBatch {
    pub items: Vec<StoreUpdateItem>,
    /// 没有排队、取预览或执行中的项；需要主人决定的项不阻塞其他更新。
    pub finished: bool,
    pub succeeded: u32,
    pub failed: u32,
    pub needs_attention: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreUpdateItem {
    pub app: UpdatablePlugin,
    pub state: StoreUpdateState,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StoreUpdateState {
    Queued,
    Checking,
    /// 由行内入口打开确认页，不自动盖住其他应用的进展。
    NeedsDecision,
    /// 复用单项任务的阶段、错误和真实结果，批次保留独立快照。
    Task {
        task: super::PluginTask,
    },
}

/// `GET /_wonton/api/store` 的响应，按这个顺序显示：官方、主人添加的来源、社区。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreListing {
    /// 官方索引里审核过的插件，按索引里的顺序。
    pub official: StoreSection,
    /// 主人添加的来源，一个来源一段，按添加的先后。
    pub added: Vec<AddedSource>,
    /// GitHub 上的社区插件（未审核），按星数从多到少。
    pub community: StoreSection,
}

/// 插件压缩包的大小上限：核心不收更大的，壳也不把更大的读进内存。
pub const MAX_PLUGIN_ARCHIVE_BYTES: u64 = 16 << 20;

/// 主人添加的一个来源（ADR-0031）：`POST /_wonton/api/store/sources` 的响应，也是商店里的一段。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AddedSource {
    /// 规范后的地址，如 `github:owner/repo` 或 `https://example.com/index.json`：删除时原样带回。
    pub address: String,
    pub kind: SourceKind,
    /// 这个来源是谁，如 `github.com/owner/repo` 或 `example.com`。
    pub provider: String,
    /// 索引自己写的名字；仓库和没写名字的索引为空。
    pub name: Option<String>,
    pub section: StoreSection,
}

/// 添加的来源是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// 一个插件仓库。
    Repo,
    /// 一个第三方索引。
    Index,
    /// 比这个 App 新的核心给的种类。
    #[serde(other)]
    Other,
}

/// `POST /_wonton/api/store/sources` 的请求体。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AddSourceRequest {
    /// 主人填的地址，原样交给核心：仓库地址、`owner/repo`、`github:` 来源，或者索引的 https 地址。
    pub address: String,
}

/// 商店的一部分列表，带着它是什么时候的、有没有问题。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreSection {
    pub plugins: Vec<StoreItem>,
    /// 列表是什么时候从来源取到的（Unix 毫秒）；本地目录里的索引，或者从没取到过时为空。
    pub fetched_at_ms: Option<u64>,
    /// 列表可能不是最新的、或者不完整时的原因；刚取到的完整列表为空。
    pub problem: Option<StoreProblem>,
    /// 来源里有、但清单读不懂所以没列出的插件。
    #[serde(default)]
    pub unreadable: Vec<StoreUnreadable>,
}

/// 清单读不懂的插件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreUnreadable {
    /// 来源，如 `github:owner/repo`。
    pub source: String,
    pub reason: String,
}

/// 商店列表的问题。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreProblem {
    pub reason: StoreFailure,
    /// 技术细节，给日志和排查用。给用户看的文字由 App 按 `reason` 写，列表的时间看 `StoreSection.fetched_at_ms`。
    pub details: String,
}

/// 商店列表的问题的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum StoreFailure {
    /// 家里的服务器连不上来源（GitHub），给的是上次取到的列表。
    Unreachable,
    /// 连上了，但来源在时限内没有答完，给的是上次取到的列表。
    Timeout,
    /// GitHub 限速了，过几分钟再试。
    RateLimited,
    /// 官方索引的内容读不懂。
    InvalidIndex,
    /// 官方索引的格式比核心新，要升级核心。
    IndexTooNew,
    /// 有的仓库没读到，列表不完整。
    Incomplete,
    /// 主人关掉了这部分（社区插件）。
    Disabled,
    /// 来源的其他问题，如索引文件不见了或者太大。
    Upstream,
    /// 比这个 App 新的核心给的原因。
    #[serde(other)]
    Other,
}

/// 商店里的一个插件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StoreItem {
    /// 安装来源，如 `github:owner/repo` 或 `index+https://example.com/index.json#app.example`；详情和预览都用它，壳不解析。
    pub source: String,
    pub id: String,
    pub title: String,
    /// 清单的 `subtitle`：标题下面的一句用途；清单没写或旧核心不给时为空。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub subtitle: Option<String>,
    pub summary: String,
    pub icon: Option<PluginIcon>,
    pub tags: Vec<String>,
    pub kind: PluginKind,
    /// 来源最新的版本；官方插件是索引里的版本。
    pub version: String,
    pub trust: PluginTrust,
    /// 核心能核实的提供方，如 `github.com/owner/repo`；上传的和预装的插件为空。清单里的 `author` 是作者自己写的，要分开显示。
    pub provider: Option<String>,
    /// 经第三方索引装的插件是索引的主机，如 `example.com`：装哪个提交由它决定。
    pub via_index: Option<String>,
    pub author: Option<PluginAuthor>,
    /// 应用的许可证原文（SPDX 表达式）；清单没写时为空。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub license: Option<String>,
    /// 许可证全文的地址（HTTPS），非 SPDX 许可证（`LicenseRef-`）用它给出处；清单没写时为空。
    #[serde(default)]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub license_url: Option<String>,
    /// GitHub 星数；官方插件为空。
    pub stars: Option<u32>,
    /// 装着的版本；没装时为空。
    pub installed_version: Option<String>,
    /// 核心按清单算出的安全档位（ADR-0080）；旧核心不给时为空。
    #[serde(default)]
    pub security_tier: Option<SecurityTier>,
    /// 装不了的原因（宿主架构不符、需要核心不支持的权限、规范版本比核心新）；能装时为空。
    pub blocked: Option<String>,
    /// 这个人可直接安装；AskAdmin 时为 false，但仍可请求管理员。
    #[serde(default)]
    pub installable: bool,
    #[serde(default)]
    pub install_gate: crate::Gate,
    /// 安全档位到了要醒目提示的程度（ADR-0080 的 High 及以上，比这个 App 新的档位也算）：商店里
    /// 标红。档位比较只在核心这一处，壳不重复。旧核心不给时按没有算。
    #[serde(default)]
    pub high_permissions: bool,
}
