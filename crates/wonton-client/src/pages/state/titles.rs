//! 提示里用的名字：用户起的名字，没有时按插件补。

use super::*;

/// 面板条目的提示名：用户起的名字，没有时按插件补。
pub(in crate::pages) fn panel_entry_title(
    entry: &PanelEntry,
    installed: &wonton_protocol::InstalledPlugins,
) -> Option<String> {
    if let Some(title) = &entry.title {
        return Some(title.clone());
    }
    match &entry.tab {
        TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => installed
            .plugins
            .iter()
            .find(|plugin| plugin.id == *plugin_id)
            .map(|plugin| plugin.title.clone()),
        _ => None,
    }
}

/// 我的应用一行提示用的名字：用户改过的名字，没有时按插件补。
pub(in crate::pages) fn app_title(
    entry: &StoredApp,
    installed: &wonton_protocol::InstalledPlugins,
) -> Option<String> {
    if let Some(title) = &entry.title {
        return Some(title.clone());
    }
    let plugin_id = entry_plugin_id(entry)?;
    installed
        .plugins
        .iter()
        .find(|plugin| plugin.id == plugin_id)
        .map(|plugin| plugin.title.clone())
        .or_else(|| entry.page.as_ref().map(|page| page.plugin_title.clone()))
}
