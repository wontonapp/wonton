//! 一页、面板项和我的应用行的合成。

use wonton_protocol::media::MediaBrowse;
use wonton_protocol::{
    InstalledPlugin, MyAppRef, NativePage, OpenPage, PanelEntry, PanelItem, PanelScope,
    PanelSource, PlacedTab, PluginState, PluginsViewModel, SidebarApp, SidebarBadge, SidebarOpen,
    TabPage, TabRef,
};

use super::super::{PagesState, StoredApp, StoredItem};
use super::{AppRow, compose_page, page_row, plugin_row, problem_badge};

/// 我的应用的一行。插件行按插件做（Bot 插件开私聊），页面行按缓存的标题和图标做。
pub(crate) fn build_app(
    state: &PagesState,
    entry: &StoredApp,
    plugins: &PluginsViewModel,
    open_pages: &[OpenPage],
) -> Option<SidebarApp> {
    let installed = plugins.installed.as_ref();
    let plugin = |plugin_id: &str| {
        installed.and_then(|list| list.plugins.iter().find(|plugin| plugin.id == plugin_id))
    };
    let row = match &entry.app {
        MyAppRef::Plugin { plugin_id } => plugin_row(entry, plugin_id, plugin(plugin_id))?,
        MyAppRef::Page { tab } => page_row(
            state,
            entry,
            tab,
            super::super::tab_plugin_id(tab),
            super::super::tab_plugin_id(tab).and_then(plugin),
        ),
    };
    let AppRow {
        plugin_id,
        tab,
        title,
        subtitle,
        icon,
        open,
    } = row;
    let page_tab = tab.or_else(|| match &open {
        SidebarOpen::Page { tab } => Some(tab.clone()),
        SidebarOpen::BotChat { .. } | SidebarOpen::ExternalBrowser { .. } => None,
    });
    let plugin = plugin_id.as_deref().and_then(plugin);
    let problem = problem_badge(entry, page_tab.as_ref(), plugin, open_pages);
    Some(SidebarApp {
        plugin_id: plugin_id.clone(),
        tab: page_tab,
        title,
        subtitle,
        open,
        icon,
        badge: SidebarBadge {
            update: plugin_id.is_some_and(|plugin_id| {
                plugins
                    .updatable
                    .iter()
                    .any(|updatable| updatable.plugin_id == plugin_id)
            }),
            problem,
            stopped: plugin.is_some_and(|plugin| matches!(plugin.status, PluginState::Stopped)),
        },
    })
}

/// 栈里的一页：页面元数据按插件或缓存合成。
pub(crate) fn build_page_item(
    state: &PagesState,
    stored: &StoredItem,
    plugins: &PluginsViewModel,
) -> TabPage {
    let placed = PlacedTab::Page {
        tab: stored.tab.clone(),
    };
    if matches!(stored.tab, TabRef::Widget { .. }) {
        return super::super::widget::page(state, &placed, stored, plugins);
    }
    let plugin = match &stored.tab {
        TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => plugins
            .installed
            .as_ref()
            .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id)),
        _ => None,
    };
    let page_id = match &stored.tab {
        TabRef::Plugin { page, .. } => page.as_deref(),
        _ => None,
    };
    build_page(state, &placed, stored, plugin, page_id, plugins, None)
}

/// 面板里的一项。面板页照全屏渲染（ADR-0052：WebView 一直是第 2 级的大小）。
pub(crate) fn build_panel_item(
    state: &PagesState,
    entry: &PanelEntry,
    scope: &PanelScope,
    plugins: &PluginsViewModel,
) -> PanelItem {
    let placed = PlacedTab::Panel {
        scope: scope.clone(),
        tab: entry.tab.clone(),
    };
    let plugin = match &entry.tab {
        TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => plugins
            .installed
            .as_ref()
            .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id)),
        _ => None,
    };
    let page_id = match &entry.tab {
        TabRef::Plugin {
            page: Some(page), ..
        } => Some(page.as_str()),
        _ => None,
    };
    let mut page = build_page(
        state,
        &placed,
        &StoredItem {
            tab: entry.tab.clone(),
            page: None,
        },
        plugin,
        page_id,
        plugins,
        None,
    );
    if let Some(title) = &entry.title {
        page.title = title.clone();
    }
    PanelItem {
        tab: entry.tab.clone(),
        page,
        attention: state.attention.contains(&placed),
        source: PanelSource::User,
        movable: true,
    }
}

/// 本机插件的页面要跨源隔离、这个平台的 WebView 给不了时交给系统浏览器（ADR-0033）。
pub(crate) fn build_page(
    state: &PagesState,
    placed: &PlacedTab,
    stored: &StoredItem,
    plugin: Option<&InstalledPlugin>,
    page_id: Option<&str>,
    plugins: &PluginsViewModel,
    pin: Option<&wonton_protocol::BotPanelPin>,
) -> TabPage {
    let page = compose_page(state, placed, stored, plugin, page_id, plugins, pin);
    let own_page = matches!(
        stored.tab,
        TabRef::Plugin { .. } | TabRef::PluginPath { .. }
    );
    let browser =
        plugin.is_some_and(|p| crate::browser::opens_in_browser(p, crate::browser::ENGINE));
    TabPage {
        opens_in_browser: own_page && browser,
        native: plugin.and_then(|p| native_page(&stored.tab, p)),
        ..page
    }
}

/// 插件的入口页能换成原生界面时是哪一个：只换入口（`page` 为空的 `TabRef::Plugin`），钉住的子页和“网页版”照旧开网页。
pub(crate) fn native_page(tab: &TabRef, plugin: &InstalledPlugin) -> Option<NativePage> {
    let TabRef::Plugin { page: None, .. } = tab else {
        return None;
    };
    match plugin.media_browse {
        Some(MediaBrowse::OpenSubsonic) => Some(NativePage::Music),
        Some(MediaBrowse::Other(_)) | None => None,
    }
}
