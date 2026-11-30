//! 从 tab 和存档行里取插件 id，按存档找已打开的项。

use super::*;

pub(in crate::pages) fn tab_plugin_id(tab: &TabRef) -> Option<&str> {
    match tab {
        TabRef::Plugin { plugin_id, .. }
        | TabRef::PluginPath { plugin_id, .. }
        | TabRef::Widget { plugin_id, .. } => Some(plugin_id),
        _ => None,
    }
}

/// 列表没读到时，从我的应用的存档里找这一行（插件行或页面行）。
pub(in crate::pages) fn stored_item_from_config(
    config: &LayoutFile,
    tab: &TabRef,
) -> Option<StoredItem> {
    config.my_apps.iter().find_map(|entry| {
        let matches = match (&entry.app, tab) {
            (MyAppRef::Page { tab: stored }, want) => stored == want,
            (
                MyAppRef::Plugin { plugin_id },
                TabRef::Plugin {
                    plugin_id: want, ..
                },
            ) => plugin_id == want,
            _ => false,
        };
        matches.then(|| StoredItem {
            tab: tab.clone(),
            page: entry.page.clone(),
        })
    })
}

pub(in crate::pages) fn entry_plugin_id(entry: &StoredApp) -> Option<&str> {
    match &entry.app {
        MyAppRef::Plugin { plugin_id } => Some(plugin_id),
        MyAppRef::Page { tab } => match tab {
            TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => {
                Some(plugin_id)
            }
            _ => None,
        },
    }
}

pub(in crate::pages) fn is_failed_install(entry: &StoredApp, plugins: &PluginsViewModel) -> bool {
    entry_plugin_id(entry).is_some_and(|id| {
        plugins.installed.as_ref().is_some_and(|installed| {
            installed
                .plugins
                .iter()
                .any(|plugin| plugin.id == id && plugin.install_failure.is_some())
        })
    })
}

pub(in crate::pages) fn is_plugin_page(entry: &StoredApp) -> bool {
    entry_plugin_id(entry).is_some()
}

pub(in crate::pages) fn pin_tab_plugin_id(pin: &wonton_protocol::BotPanelPin) -> Option<&str> {
    match &pin.tab {
        TabRef::Plugin { plugin_id, .. }
        | TabRef::PluginPath { plugin_id, .. }
        | TabRef::UiResource { plugin_id, .. } => Some(plugin_id),
        _ => None,
    }
}
