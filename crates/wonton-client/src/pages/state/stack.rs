//! 栈和面板选中的有效性。

use super::*;

/// 栈里的页面失效了就弹出去；面板上次看的那页被拿掉就回到第一页。
pub(in crate::pages) fn ensure_stack(state: &mut PagesState, plugins: &PluginsViewModel) {
    let stack = std::mem::take(&mut state.stack);
    state.stack = stack
        .into_iter()
        .filter(|item| match &item.tab {
            // 插件还在、只是页面被新版本拿掉的打开页留着：状态页如实说被移走，不悄悄关掉。
            // 插件整个没了的行在 remove_uninstalled 里已清。
            TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. }
                if plugins.installed.as_ref().is_none_or(|list| {
                    list.plugins.iter().any(|plugin| plugin.id == *plugin_id)
                }) =>
            {
                true
            }
            other => page_available(other, plugins),
        })
        .collect();
    if let Some(selected) = &state.panel_selected
        && !state
            .config
            .panel
            .iter()
            .any(|entry| entry.tab == *selected)
    {
        state.panel_selected = None;
    }
    for room in state.rooms.values_mut() {
        if let Some(selected) = &room.selected
            && !room.panel.pages.iter().any(|entry| entry.tab == *selected)
        {
            room.selected = None;
        }
    }
}
