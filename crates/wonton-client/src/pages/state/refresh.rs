//! 每次刷新的流水线：先对齐服务器和配对状态，再依次走新装、重载计数、卸载和元数据，最后收拾栈。

use super::*;

/// 每次刷新：换服务器、卸载、元数据、栈里失效的页面和面板的选择。
pub(in crate::pages) fn refresh_state(
    state: &mut PagesState,
    plugins: &PluginsViewModel,
    home: &HomeViewModel,
) -> bool {
    let mut config_changed = false;
    let server_changed = home.server_id.is_some() && state.config.server_id != home.server_id;
    if server_changed || state.paired != home.server_id.is_some() {
        sanitize_bar(&mut state.config.bar);
        state.settle_tab();
        // 换服务器和配对状态变了都先回 Agent 根页，别把上一台的选择带过去。
        state.tab = BarEntry::Agent;
    }
    if server_changed {
        if state.config.server_id.is_some() && state.config.server_id != home.server_id {
            clear_plugin_config(state);
        }
        if state.config.server_id.is_none() {
            // 第一次配上服务器：插件都在侧边栏里，自动加入按默认开。
            state.config.auto_add = true;
            state.stack.clear();
        }
        state.config.server_id = home.server_id.clone();
        state.config.my_apps_initialized = false;
        config_changed = true;
        state.previous_plugins = None;
        state.failures.clear();
        state.reloads.clear();
        state.connected = matches!(home.status, HomeStatus::Connected);
    }
    state.paired = home.server_id.is_some();
    // 新装判断要对着上一份快照，放在快照被覆盖之前。
    if let Some(installed) = &plugins.installed {
        config_changed |= auto_add_new(state, installed, plugins);
    }
    update_reload_counters(state, plugins, home, server_changed);
    if let Some(installed) = &plugins.installed {
        config_changed |= remove_uninstalled(state, installed);
        config_changed |= update_metadata(state, installed);
    }
    ensure_stack(state, plugins);
    config_changed
}
