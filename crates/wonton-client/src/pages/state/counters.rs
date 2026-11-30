//! 重载计数：插件版本或状态变了就重载它的页面，连接恢复后重试失败的页面。

use super::*;

pub(in crate::pages) fn update_reload_counters(
    state: &mut PagesState,
    plugins: &PluginsViewModel,
    home: &HomeViewModel,
    server_changed: bool,
) {
    if let Some(installed) = &plugins.installed {
        if !server_changed {
            for plugin in &installed.plugins {
                if let Some(previous) = state
                    .previous_plugins
                    .as_ref()
                    .and_then(|previous| previous.get(&plugin.id))
                    && (previous.revision != plugin.revision
                        || (matches!(
                            previous.status,
                            PluginState::Stopped | PluginState::Installing
                        ) && matches!(plugin.status, PluginState::Running { .. })))
                {
                    reload_plugin_pages(state, &plugin.id);
                }
            }
        }
        state.previous_plugins = Some(
            installed
                .plugins
                .iter()
                .filter(|plugin| plugin.install_failure.is_none())
                .map(|plugin| {
                    (
                        plugin.id.clone(),
                        PreviousPlugin {
                            status: plugin.status.clone(),
                            revision: plugin.revision.clone(),
                        },
                    )
                })
                .collect(),
        );
    } else {
        state.previous_plugins = None;
    }
    let connected = matches!(home.status, HomeStatus::Connected);
    if connected && !state.connected && !server_changed {
        let failed: Vec<PlacedTab> = state.failures.keys().cloned().collect();
        for placed in failed {
            state.failures.remove(&placed);
            increment_reload(state, &placed);
        }
    }
    state.connected = connected;
}
