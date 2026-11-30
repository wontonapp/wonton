//! 插件升级后跟上它的标题和图标，用户起的名字不动。

use super::*;

pub(in crate::pages) fn update_metadata(
    state: &mut PagesState,
    installed: &wonton_protocol::InstalledPlugins,
) -> bool {
    let mut changed = false;
    for entry in &mut state.config.my_apps {
        // 插件升级换了标题或图标要跟上；用户起的名字不动。
        let MyAppRef::Page { tab } = &entry.app else {
            continue;
        };
        let plugin_id = match tab {
            TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => plugin_id,
            _ => continue,
        };
        let Some(plugin) = installed
            .plugins
            .iter()
            .find(|plugin| plugin.id == *plugin_id)
        else {
            continue;
        };
        let fresh = match tab {
            TabRef::Plugin { page, .. } => metadata_for_plugin(plugin, page.as_deref()),
            _ => entry.page.as_ref().map(|old| StoredPage {
                plugin_title: plugin.title.clone(),
                title: old.title.clone(),
                icon: TabIcon::Plugin {
                    icon: plugin.icon.clone(),
                },
                layout: old.layout,
            }),
        };
        let Some(fresh) = fresh else {
            continue;
        };
        if entry.page.as_ref() != Some(&fresh) {
            entry.page = Some(fresh);
            changed = true;
        }
    }
    changed
}
