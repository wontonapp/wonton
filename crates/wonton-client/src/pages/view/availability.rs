//! 页面现在能不能打开、插件是不是在运行。

use wonton_protocol::{PluginState, PluginsViewModel, TabRef};

use super::super::{PagesState, bot};
use super::is_https_url;

/// 这个页面现在能不能打开（栈和面板共用）：插件页要清单里还有、插件网页也还在。
pub(crate) fn page_available(tab: &TabRef, plugins: &PluginsViewModel) -> bool {
    match tab {
        // MCP Apps 宿主页随 Bot 钉页来：钉页拉取流程建的条目才可打开。
        TabRef::UiResource { .. } => false,
        TabRef::Url { url } => is_https_url(url),
        TabRef::Plugin { plugin_id, page } => plugins
            .installed
            .as_ref()
            .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
            .is_some_and(|plugin| match page {
                Some(page) => plugin.tabs.iter().any(|tab| tab.id == *page),
                None => plugin.web_url.is_some() || plugin.link_url.is_some(),
            }),
        TabRef::PluginPath { plugin_id, .. } => plugins
            .installed
            .as_ref()
            .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
            .is_some_and(|plugin| plugin.web_url.is_some()),
        TabRef::Bot { .. } | TabRef::SharedApp { .. } => true,
        TabRef::Widget { .. } => super::super::widget::available(tab, plugins),
        TabRef::Rooms | TabRef::Inbox => true,
    }
}

pub(crate) fn plugin_is_running(
    state: &PagesState,
    tab: &TabRef,
    plugins: &PluginsViewModel,
) -> bool {
    if let TabRef::Bot { bot, .. } = tab {
        return bot::ready_page(state, bot).is_some();
    }
    let plugin_id = match tab {
        TabRef::Plugin { plugin_id, .. }
        | TabRef::PluginPath { plugin_id, .. }
        | TabRef::UiResource { plugin_id, .. }
        | TabRef::Widget { plugin_id, .. } => plugin_id,
        _ => return false,
    };
    plugins
        .installed
        .as_ref()
        .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
        .is_some_and(|plugin| matches!(plugin.status, PluginState::Running { .. }))
}
