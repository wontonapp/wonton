//! 插件卸载和换服务器时清掉绑在插件上的行、栏项、栈、面板、钉页和房间面板。

use super::*;

#[allow(clippy::too_many_lines)] // 一次把我的应用、栏、打开页和提示都清干净，拆开要来回传同一份状态。
pub(in crate::pages) fn remove_uninstalled(
    state: &mut PagesState,
    installed: &wonton_protocol::InstalledPlugins,
) -> bool {
    let gone = |plugin_id: &str| {
        !installed
            .plugins
            .iter()
            .any(|plugin| plugin.id == plugin_id)
    };
    let mut removed = Vec::new();
    state.config.my_apps.retain(|entry| {
        let keep = !entry_plugin_id(entry).is_some_and(gone);
        if !keep
            && let Some(title) = app_title(entry, installed)
            && !state.uninstalled.contains(&title)
        {
            removed.push((entry_tab(entry), title.clone()));
            state.uninstalled.push(title);
        }
        keep
    });
    let bar_before = state.config.bar.len();
    state
        .config
        .bar
        .retain(|entry| !bar_plugin_id(entry).is_some_and(gone));
    if state.config.bar.len() < bar_before {
        state.bar_full = false;
    }
    // 插件卸了只拿掉那一项；用户删掉的根页不复活，栏可以暂时是空的。
    state.settle_tab();
    state.stack.retain(|item| {
        let missing = tab_plugin_id(&item.tab).is_some_and(gone);
        if missing && !removed.iter().any(|(tab, _)| *tab == item.tab) {
            removed.push((item.tab.clone(), item_title(item)));
        }
        !missing
    });
    // 主面板里的页面一起拿掉，提示一次（和我的应用一样）。
    state.config.panel.retain(|entry| {
        let keep = match &entry.tab {
            TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => {
                !gone(plugin_id)
            }
            _ => true,
        };
        if !keep
            && let Some(title) = panel_entry_title(entry, installed)
            && !state.uninstalled.contains(&title)
        {
            state.uninstalled.push(title);
        }
        keep
    });
    // Bot 钉的页指向没了的插件：钉页清掉，标题进提示，键和红点也清。
    let gone_bots: Vec<wonton_protocol::BotPanelPin> = state
        .bot_pins
        .iter()
        .filter(|pin| pin_tab_plugin_id(pin).is_some_and(gone))
        .cloned()
        .collect();
    state
        .bot_pins
        .retain(|pin| !pin_tab_plugin_id(pin).is_some_and(gone));
    for pin in &gone_bots {
        if !state.uninstalled.contains(&pin.title) {
            state.uninstalled.push(pin.title.clone());
        }
        let placed = PlacedTab::Panel {
            scope: pin.scope.clone(),
            tab: pin.tab.clone(),
        };
        state.failures.remove(&placed);
        state.attention.remove(&placed);
        if pin.scope == PanelScope::Main && state.panel_selected.as_ref() == Some(&pin.tab) {
            state.panel_selected = None;
        }
    }
    // 打开的房间的面板也拿掉；写回房间账号数据的活儿交给 recompute 收尾（记下是哪几个插件）。
    for room in state.rooms.values_mut() {
        room.panel.pages.retain(|entry| match &entry.tab {
            TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => {
                let removed = gone(plugin_id);
                if removed && !room.removed.contains(plugin_id) {
                    room.removed.push(plugin_id.clone());
                }
                !removed
            }
            _ => true,
        });
    }
    for (tab, title) in &removed {
        let key = |place: fn(TabRef) -> PlacedTab| place(tab.clone());
        state.failures.remove(&key(|tab| PlacedTab::Page { tab }));
        state.failures.remove(&key(|tab| PlacedTab::Panel {
            scope: PanelScope::Main,
            tab,
        }));
        state.attention.remove(&key(|tab| PlacedTab::Page { tab }));
        state.attention.remove(&key(|tab| PlacedTab::Panel {
            scope: PanelScope::Main,
            tab,
        }));
        if !state.uninstalled.contains(title) && tab_plugin_id(tab).is_some() {
            state.uninstalled.push(title.clone());
        }
        if state.panel_selected.as_ref() == Some(tab) {
            state.panel_selected = None;
        }
    }
    !removed.is_empty() || state.rooms.values().any(|room| !room.removed.is_empty())
}

pub(in crate::pages) fn clear_plugin_config(state: &mut PagesState) {
    state.config.my_apps.retain(|entry| !is_plugin_page(entry));
    let bar_before = state.config.bar.len();
    state
        .config
        .bar
        .retain(|entry| bar_plugin_id(entry).is_none());
    if state.config.bar.len() < bar_before {
        state.bar_full = false;
    }
    // 换服务器只拿掉绑在插件上的项；用户删掉的根页不复活。
    state.settle_tab();
    state.config.panel.clear();
    state.stack.clear();
    state.attention.clear();
    state.panel_selected = None;
}
