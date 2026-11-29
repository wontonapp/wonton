use serde::{Deserialize, Serialize};

use crate::BotRef;

/// 指一个页面。操作都用它，壳从 [`super::stack::OpenPage::tab`] 或插件列表拿，不自己拼。
///
/// 主界面的两个根页是底栏项（[`crate::BarEntry`]），不是页面；这里只留压栈的页面。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TabRef {
    /// 所有会话页（侧边栏“所有会话”和通知的落点）。
    ///
    /// 旧的 `{"type":"chat"}` 就是它：不迁移，读的时候按 `rooms` 收。
    #[serde(alias = "chat")]
    Rooms,
    /// 收件箱页（顶栏铃铛、侧边栏的同一入口）。
    Inbox,
    Plugin {
        plugin_id: String,
        /// 清单 `tabs` 里的 `id`；空的是没声明 `tabs` 的插件的网页入口（`webui`）。
        page: Option<String>,
    },
    /// 插件网站里的某一页：网页入口下的路径（含查询和 `#` 后面的部分），只认同一个插件网站。
    /// 从正在看的页面加进我的应用或面板的（[`PageAction::PinCurrentPage`](crate::PageAction::PinCurrentPage)），
    /// 或者编辑器里给插件填的路径。
    PluginPath { plugin_id: String, path: String },
    /// 独立 Bot 网页。选择、我的应用、面板、桥及媒体操作都保留这个身份，不借用插件默认页。
    /// URL 来自同一 BotRef 的 BotView.web；没有已核实的 Ready 时不能用插件 web_url 代替。
    Bot {
        bot: BotRef,
        /// 空值打开清单入口；非空为同一 Bot origin 内的路径，加进我的应用时使用，不存完整 URL。
        #[serde(default)]
        path: Option<String>,
    },
    /// 公网网页，只收 `https://`。手机直接访问，不经隧道：没有登录身份、桥和 `--wonton-*` 变量，
    /// 存储和插件页面分开。
    Url { url: String },
    /// 插件的 MCP Apps 界面（`ui://` 资源），Bot 钉上来的（ADR-0052）。核心另给宿主页，
    /// 界面在隔离的 iframe 里，只经 MCP Apps 的 postMessage 说话。
    UiResource {
        plugin_id: String,
        resource_uri: String,
    },
    /// 分享页与本机插件页、其他来源的同名插件分别持有网页状态；不授予主人管理操作。
    SharedApp {
        owner_user_id: String,
        plugin_id: String,
    },
    /// 插件网页作为 Matrix widget 在某个房间里打开（ADR-0096）：全屏盖在聊天上，不能固定。
    /// 每次打开都是新的 widget 会话，关掉、换房间或退出登录时结束；同一时间只有一个。
    Widget { plugin_id: String, room_id: String },
}
