//! 每次刷新的状态推导：换服务器、新装自动加入、卸载清理、重载计数和栈的有效性。
//! 只经由 [`super`] 的输入和 [`PagesState`] 改状态，不碰发布和持久化。
//!
//! 类型留在本文件；每一步分给子模块：`refresh` 串起流水线，`auto_add`、`counters`、
//! `uninstall`、`metadata`、`stack` 各管一步，`view` 给空视图，`titles`、`lookup`、`problem` 是共用的取值。

use super::*;

#[derive(Clone)]
pub(super) struct PreviousPlugin {
    status: PluginState,
    revision: String,
}

#[derive(Clone)]
pub(super) struct PagesState {
    pub(super) config: LayoutFile,
    pub(super) problem: Option<PagesProblem>,
    pub(super) read_problem: Option<PagesProblem>,
    pub(super) action_problem: Option<(PinAction, PagesProblem)>,
    /// 打开着的页面，从底到顶；空就是根页面。
    pub(super) stack: Vec<StoredItem>,
    pub(super) content: HashMap<TabRef, content::ContentPage>,
    /// 配上了服务器：根页面是聊天；没配对时根是应用网格页（配对页在它上面）。
    pub(super) paired: bool,
    /// 当前选中的底栏项（ADR-0126）。选中的应用项压栈打开，选中的根页只在栈空时露出。
    pub(super) tab: BarEntry,
    /// 刚才加项因为满了被拒；下一次加成功时清掉。
    pub(super) bar_full: bool,
    /// 加载失败和重载计数都按页面实例记：同一页面在栈里和面板里是两份（ADR-0052）。
    pub(super) failures: HashMap<PlacedTab, (TabLoadFailure, Option<u16>)>,
    pub(super) reloads: HashMap<PlacedTab, u64>,
    pub(super) uninstalled: Vec<String>,
    pub(super) previous_plugins: Option<HashMap<String, PreviousPlugin>>,
    pub(super) connected: bool,
    /// 面板页要求关注（红点），翻到就清。按实例记。
    pub(super) attention: HashSet<PlacedTab>,
    /// 主面板上次看的那一页（本机记住，不同步）。
    pub(super) panel_selected: Option<TabRef>,
    /// 每个房间独立保留面板、选中页与入口状态。
    pub(super) rooms: HashMap<String, room_panels::RoomPanelState>,
    /// Bot 往主面板钉的页（服务器上的，ADR-0052 的 bot 钉页）。不算进用户的面板条目。
    pub(super) bot_pins: Vec<BotPanelPin>,
    /// 每个 Bot 的钉页同意（设置里显示和收回）。
    pub(super) bot_pin_consents: Vec<wonton_protocol::BotPinOwner>,
    /// 核心地址：MCP Apps 的宿主页按它拼。
    pub(super) core_url: Option<Url>,
    /// 拉 Bot 钉页失败的原因（和配置文件的 problem 分开）。
    pub(super) pins_problem: Option<PagesProblem>,
    /// 还没答的摄像头/麦克风询问（一次只有一张，页面关掉就清）。
    pub(super) media_prompt: Option<PendingMediaPrompt>,
    /// 打开的 widget 页（ADR-0096），同一时间只有一个。
    pub(super) widget: Option<widget::WidgetPage>,
    /// Bot 和它们的网页就绪状态（chat 的视图镜像过来的，ADR-0052）。
    pub(super) bots: Vec<BotView>,
}

impl PagesState {
    /// 选中项还在栏上就用它；被别的设备删掉了就落到第一项。
    pub(super) fn settle_tab(&mut self) {
        if !self.config.bar.contains(&self.tab) {
            self.tab = self.config.bar.first().cloned().unwrap_or(BarEntry::Agent);
        }
    }
}

mod auto_add;
mod counters;
mod lookup;
mod metadata;
mod problem;
mod refresh;
mod stack;
mod titles;
mod uninstall;
mod view;

pub(super) use auto_add::auto_add_new;
pub(super) use counters::update_reload_counters;
pub(super) use lookup::{
    entry_plugin_id, is_failed_install, is_plugin_page, pin_tab_plugin_id, stored_item_from_config,
    tab_plugin_id,
};
pub(super) use metadata::update_metadata;
pub(super) use problem::storage_problem;
pub(super) use refresh::refresh_state;
pub(super) use stack::ensure_stack;
pub(super) use titles::{app_title, panel_entry_title};
pub(super) use uninstall::{clear_plugin_config, remove_uninstalled};
pub(super) use view::empty_view;
