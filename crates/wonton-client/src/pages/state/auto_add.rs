//! 首次读到列表时初始化我的应用，之后只追加新装的应用。

use super::*;

/// 首份列表初始化默认入口；已有偏好只追加新装的应用，不回填用户移除过的行。
pub(in crate::pages) fn auto_add_new(
    state: &mut PagesState,
    installed: &wonton_protocol::InstalledPlugins,
    plugins: &PluginsViewModel,
) -> bool {
    let initialize = !state.config.my_apps_initialized;
    if !initialize && state.previous_plugins.is_none() {
        return false;
    }
    state.config.my_apps_initialized = true;
    if !state.config.auto_add {
        return initialize;
    }
    let mut changed = initialize;
    for plugin in &installed.plugins {
        if plugin.install_failure.is_some()
            || (plugin.web_url.is_none()
                && plugin.bot_user_id.is_none()
                && plugin.link_url.is_none())
        {
            continue;
        }
        if (!initialize
            && state
                .previous_plugins
                .as_ref()
                .is_some_and(|previous| previous.contains_key(&plugin.id)))
            || state.config.has_plugin(&plugin.id)
        {
            continue;
        }
        let app = MyAppRef::Plugin {
            plugin_id: plugin.id.clone(),
        };
        if let Ok(item) = stored_app(&app, plugins, None) {
            state.config.my_apps.push(item);
            changed = true;
        }
    }
    changed
}
