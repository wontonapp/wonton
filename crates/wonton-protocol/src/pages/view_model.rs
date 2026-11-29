use serde::{Deserialize, Serialize};

use super::{OpenPage, PagesProblem, TabCandidate, TabMediaPrompt, TabRef};
use crate::{BarEntry, BarViewModel};

/// 主界面和打开着的页面。壳按 [`PagesViewModel::stack`] 渲染，栈顶在最上面。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PagesViewModel {
    /// 当前选中的根页（`Agent` 或 `Apps`）。点应用项只把它的整页压栈，不改这里；两个根页删出栏也选得动。
    pub tab: BarEntry,
    /// 底栏的成员和展示；只在两个根页上画，压着页面时壳不画。
    pub bar: BarViewModel,
    /// 打开着的页面，从底到顶；空就是 [`Self::tab`] 那个根页面。最后一个元素是当前页。
    pub stack: Vec<OpenPage>,
    /// 刚被卸载、已从我的应用移除的插件的标题，提示一次，见
    /// [`PageAction::DismissUninstalledTabs`](crate::PageAction::DismissUninstalledTabs)。
    pub uninstalled: Vec<String>,
    /// 配置文件读不了，我的应用退回默认。改任何一项后，文件重写，这里变空。
    pub problem: Option<PagesProblem>,
    /// 还没加进我的应用、可以加进去的：已装插件的页面，按插件顺序。我的应用本身在
    /// [`crate::SidebarViewModel::apps`]，侧边栏和编辑态渲染同一份。
    #[serde(default)]
    pub my_app_candidates: Vec<TabCandidate>,
    /// 新装的应用自动加到我的应用末尾，见 [`PageAction::SetAutoAddApps`](crate::PageAction::SetAutoAddApps)。
    pub auto_add: bool,
    /// 主聊天页下拉面板里的页面，按显示顺序（ADR-0052）。空的时候壳画大加号。
    #[serde(default)]
    pub panel: Vec<crate::PanelItem>,
    /// 还没放进主面板、可以放进去的页面：已装插件的页面，去掉已经在面板里的。
    /// 插件里的某一页和公网网页不走这里：钉当前页（[`PageAction::PinCurrentPage`](crate::PageAction::PinCurrentPage)）
    /// 或在编辑面板里填。
    #[serde(default)]
    pub panel_candidates: Vec<TabCandidate>,
    /// 主面板上次看的那一页（本机记住，不同步），下次拉开还是它。没记住时为 `None`，壳从第一页开。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_selected: Option<TabRef>,
    /// 本机改动还没同步上账号数据（多半是断网）：按不确定显示，连上后自动重试，不是错误。
    #[serde(default)]
    pub sync_stale: bool,
    /// 每个 Bot 往主面板钉页的同意（服务器上的）；设置里按它显示和收回。
    #[serde(default)]
    pub bot_pin_consents: Vec<crate::BotPinOwner>,
    /// 插件页在问摄像头和麦克风：壳画成平台风格的弹窗（允许 / 不允许）。一次只有一张，
    /// 页面关掉或答完就清；决定按插件记在本机（[`PluginAction::SetPluginMediaPermission`](crate::PluginAction::SetPluginMediaPermission)）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_prompt: Option<TabMediaPrompt>,
}
