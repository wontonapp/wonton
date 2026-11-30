//! 面板里的页面：加、删、拖动排序，以及放进来之前的校验。

use super::*;

impl PagesLink {
    /// 把页面放进面板的最后。`title` 是用户起的名字（钉当前页时带上），候选页来的没有。
    pub(in crate::pages) fn add_panel_page(
        &self,
        scope: PanelScope,
        tab: TabRef,
        title: Option<String>,
    ) -> Result<(), CoreError> {
        let (plugins, _, _) = self.inputs();
        {
            let state = lock(&self.state);
            let entries = panel_entries(&state, &scope)?;
            if entries.iter().any(|entry| entry.tab == tab) {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "panel-page-already-there"
                )));
            }
            let bot_pages = state
                .bot_pins
                .iter()
                .filter(|pin| pin.scope == scope)
                .filter(|pin| !entries.iter().any(|entry| entry.tab == pin.tab))
                .count();
            if entries.len() + bot_pages >= MAX_PANEL_PAGES {
                return Err(invalid(&l10n!(CATALOG, language(), "panel-full")));
            }
        }
        let state = lock(&self.state);
        check_placeable(&tab, &plugins, &state)?;
        let title = Some(title.unwrap_or_else(|| default_panel_title(&tab, &plugins, &state)));
        drop(state);
        match scope {
            PanelScope::Main => self.config_change(|state, _| {
                state.config.panel.push(PanelEntry { tab, title });
                Ok(())
            }),
            PanelScope::Room { room_id } => self.write_room_panel(&room_id, |panel| {
                panel.pages.push(PanelEntry { tab, title });
            }),
        }
    }

    pub(in crate::pages) fn remove_panel_page(
        &self,
        scope: PanelScope,
        tab: TabRef,
    ) -> Result<(), CoreError> {
        // Bot 钉的页在服务器上：没有用户自己放的同名页时，经接口拿掉。
        let bot_pin = {
            let state = lock(&self.state);
            let user_has = panel_entries(&state, &scope)
                .is_ok_and(|entries| entries.iter().any(|entry| entry.tab == tab));
            (!user_has)
                .then(|| {
                    state
                        .bot_pins
                        .iter()
                        .find(|pin| pin.scope == scope && pin.tab == tab)
                        .cloned()
                })
                .flatten()
        };
        if let Some(pin) = bot_pin {
            let weak = lock(&self.weak).clone();
            self.runtime.spawn(async move {
                let Some(link) = weak.upgrade() else { return };
                match link.remove_bot_pin(&pin.id).await {
                    Ok(()) => {
                        let mut state = lock(&link.state);
                        state.bot_pins.retain(|candidate| candidate.id != pin.id);
                        if matches!(
                            state.action_problem.as_ref().map(|(action, _)| action),
                            Some(PinAction::Remove(current)) if current == &pin.id
                        ) {
                            state.action_problem = None;
                        }
                        drop(state);
                        link.recompute();
                    }
                    Err(problem) => {
                        link.runtime_change(|state, _| {
                            state.action_problem =
                                Some((PinAction::Remove(pin.id.clone()), problem));
                            Ok(())
                        })
                        .ok();
                    }
                }
            });
            return Ok(());
        }
        match &scope {
            PanelScope::Main => self.config_change(|state, _| {
                let index = state
                    .config
                    .panel
                    .iter()
                    .position(|entry| entry.tab == tab)
                    .ok_or_else(not_in_panel)?;
                state.config.panel.remove(index);
                state.attention.remove(&PlacedTab::Panel {
                    scope: PanelScope::Main,
                    tab: tab.clone(),
                });
                if state.panel_selected.as_ref() == Some(&tab) {
                    state.panel_selected = None;
                }
                Ok(())
            }),
            PanelScope::Room { room_id } => {
                let room_id = room_id.clone();
                {
                    let state = lock(&self.state);
                    panel_entries(&state, &scope)?
                        .iter()
                        .find(|entry| entry.tab == tab)
                        .ok_or_else(not_in_panel)?;
                }
                self.write_room_panel(&room_id, move |panel| {
                    panel.pages.retain(|entry| entry.tab != tab);
                })
            }
        }
    }

    pub(in crate::pages) fn move_panel_page(
        &self,
        scope: PanelScope,
        tab: TabRef,
        index: u32,
    ) -> Result<(), CoreError> {
        match &scope {
            PanelScope::Main => {
                let fixed = {
                    let state = lock(&self.state);
                    !state.config.panel.iter().any(|entry| entry.tab == tab)
                        && state
                            .bot_pins
                            .iter()
                            .any(|pin| pin.scope == scope && pin.tab == tab)
                };
                if fixed {
                    return Ok(());
                }
                self.config_change(|state, _| move_entry(&mut state.config.panel, &tab, index))
            }
            PanelScope::Room { room_id } => {
                let room_id = room_id.clone();
                {
                    let state = lock(&self.state);
                    let entries = panel_entries(&state, &scope)?;
                    if !entries.iter().any(|entry| entry.tab == tab) {
                        // Bot 钉的页按钉的先后固定，拖动当成功但不动。
                        if state
                            .bot_pins
                            .iter()
                            .any(|pin| pin.scope == scope && pin.tab == tab)
                        {
                            return Ok(());
                        }
                        return Err(not_in_panel());
                    }
                    if index as usize >= entries.len() {
                        return Err(invalid(&l10n!(
                            CATALOG,
                            language(),
                            "panel-index-out-of-range"
                        )));
                    }
                }
                self.write_room_panel(&room_id, move |panel| {
                    if let Some(current) = panel.pages.iter().position(|entry| entry.tab == tab) {
                        let entry = panel.pages.remove(current);
                        let at = (index as usize).min(panel.pages.len());
                        panel.pages.insert(at, entry);
                    }
                })
            }
        }
    }
}

fn panel_entries<'a>(
    state: &'a PagesState,
    scope: &PanelScope,
) -> Result<&'a Vec<PanelEntry>, CoreError> {
    match scope {
        PanelScope::Main => Ok(&state.config.panel),
        PanelScope::Room { room_id } => state
            .rooms
            .get(room_id)
            .map(|room| &room.panel.pages)
            .ok_or_else(not_in_panel),
    }
}

pub(super) fn not_in_panel() -> CoreError {
    invalid(&l10n!(CATALOG, language(), "panel-page-not-there"))
}

/// 只有插件页、插件里的某一页和公网网页能放进面板；插件不在了（或还没装好列表）放不了。
fn check_placeable(
    tab: &TabRef,
    plugins: &PluginsViewModel,
    state: &PagesState,
) -> Result<(), CoreError> {
    match tab {
        TabRef::Bot { .. } => bot::stored_item(state, tab, None).map(|_| ()),
        TabRef::Plugin { .. } | TabRef::PluginPath { .. } => {
            let Some(installed) = plugins.installed.as_ref() else {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "tabs-view-plugin-list-not-ready"),
                });
            };
            let id = match tab {
                TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => {
                    plugin_id
                }
                _ => unreachable!("matched above"),
            };
            let Some(plugin) = installed.plugins.iter().find(|plugin| plugin.id == *id) else {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-unknown-plugin"
                )));
            };
            checked_plugin_path(tab, plugin).map(|_| ())
        }
        TabRef::Url { url } => {
            if is_https_url(url) {
                return Ok(());
            }
            Err(invalid(&l10n!(CATALOG, language(), "panel-pin-not-https")))
        }
        _ => Err(invalid(&l10n!(
            CATALOG,
            language(),
            "panel-page-unsupported"
        ))),
    }
}

/// 没给名字时的默认标题：插件页用清单标题，网址用域名。
fn default_panel_title(tab: &TabRef, plugins: &PluginsViewModel, state: &PagesState) -> String {
    match tab {
        TabRef::Bot { bot, .. } => state
            .bots
            .iter()
            .find(|view| view.bot == *bot)
            .map(|view| view.name.clone())
            .unwrap_or_else(|| bot.bot.clone()),
        TabRef::Plugin { plugin_id, .. } | TabRef::PluginPath { plugin_id, .. } => plugins
            .installed
            .as_ref()
            .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
            .map(|plugin| plugin.title.clone())
            .unwrap_or_default(),
        TabRef::Url { url } => Url::parse(url)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_owned))
            .unwrap_or_else(|| url.clone()),
        _ => String::new(),
    }
}

fn move_entry(entries: &mut Vec<PanelEntry>, tab: &TabRef, index: u32) -> Result<(), CoreError> {
    let index = index as usize;
    if index >= entries.len() {
        return Err(invalid(&l10n!(
            CATALOG,
            language(),
            "panel-index-out-of-range"
        )));
    }
    let Some(current) = entries.iter().position(|entry| entry.tab == *tab) else {
        return Err(not_in_panel());
    };
    let entry = entries.remove(current);
    entries.insert(index, entry);
    Ok(())
}
