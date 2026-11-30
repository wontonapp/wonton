//! 把状态和映射出的视图发布出去，并同步给插件链和房间订阅。

use std::collections::HashSet;

use super::*;

impl PagesLink {
    pub(super) fn publish(&self, view: PagesViewModel, plugins: &PluginsViewModel) {
        let page = view
            .stack
            .last()
            .map(|open| &open.tab)
            .filter(|tab| matches!(tab, TabRef::Plugin { .. } | TabRef::PluginPath { .. }));
        self.plugins.set_active_page(page);
        // 可见插件从栈顶推导：端口映射的自动开关不再靠壳上报（ADR-0072、ADR-0095）。
        // widget 页也算（ADR-0096 第 4 节）：通话的媒体走插件声明的端口，页面在栈顶时映射开着。
        let visible = view.stack.last().map(|open| &open.tab).filter(|tab| {
            matches!(
                tab,
                TabRef::Plugin { .. } | TabRef::PluginPath { .. } | TabRef::Widget { .. }
            )
        });
        let mut visible: HashSet<String> = visible
            .and_then(tab_plugin_id)
            .map(str::to_owned)
            .into_iter()
            .collect();
        {
            let state = lock(&self.state);
            for (tab, content) in &state.content {
                if let Some(plugin_id) = match tab {
                    TabRef::Bot { bot, .. } => Some(bot.plugin_id.as_str()),
                    _ => tab_plugin_id(tab),
                } {
                    visible.insert(plugin_id.to_owned());
                }
                let page = build_page_item(&state, &content.stored, plugins);
                content.view.send_if_modified(|current| {
                    if *current == page {
                        return false;
                    }
                    *current = page;
                    true
                });
            }
        }
        self.plugins.set_visible_plugins(visible);
        let apps = {
            let state = lock(&self.state);
            state
                .config
                .my_apps
                .iter()
                .filter(|entry| !is_failed_install(entry, plugins))
                .filter_map(|entry| build_app(&state, entry, plugins, &view.stack))
                .collect()
        };
        let more_apps = !view.my_app_candidates.is_empty();
        self.plugins.set_sidebar_apps(apps, more_apps);
        self.view.send_replace(view);
        let widget = widget::open_generation(&lock(&self.state));
        self.settle_widget(widget);
        self.publish_room_views(plugins);
    }
}
