//! 底栏：成员、标签、图标和角标。

use wonton_protocol::{
    BarEntry, BarIcon, BarItem, BarViewModel, ChatViewModel, MAX_BAR_ITEMS, MyAppRef,
    OwnPrivateBotView, PluginState, PluginsViewModel, TabIcon,
};

use super::super::PagesState;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;

/// 底栏的展示：按存下的成员和顺序；插件没了的应用项不画。
pub(crate) fn bar_view(
    state: &PagesState,
    plugins: &PluginsViewModel,
    chat: &ChatViewModel,
) -> BarViewModel {
    let installed = plugins.installed.as_ref();
    let plugin = |plugin_id: &str| {
        installed.and_then(|list| list.plugins.iter().find(|plugin| plugin.id == plugin_id))
    };
    let items = state
        .config
        .bar
        .iter()
        .filter_map(|entry| {
            let (label, icon) = match entry {
                BarEntry::Agent => (l10n!(CATALOG, language(), "tabs-bar-agent"), BarIcon::Agent),
                BarEntry::Apps => (l10n!(CATALOG, language(), "tabs-bar-apps"), BarIcon::Apps),
                BarEntry::App { app } => {
                    let stored = state.config.my_apps.iter().find(|row| &row.app == app);
                    let (title, icon) = match app {
                        MyAppRef::Plugin { plugin_id } => match plugin(plugin_id) {
                            Some(plugin) => (
                                stored
                                    .and_then(|row| row.title.clone())
                                    .unwrap_or_else(|| plugin.title.clone()),
                                plugin.icon.clone(),
                            ),
                            // 插件列表还没读到：用我的应用里存的标题和图标，别让栏少项。
                            None if installed.is_none() => (
                                stored
                                    .and_then(|row| row.title.clone())
                                    .unwrap_or_else(|| plugin_id.clone()),
                                stored.and_then(|row| row.page.as_ref()).and_then(
                                    |page| match &page.icon {
                                        TabIcon::Plugin { icon } => icon.clone(),
                                        TabIcon::Monochrome { .. } => None,
                                    },
                                ),
                            ),
                            None => return None,
                        },
                        MyAppRef::Page { tab } => {
                            if let Some(plugin_id) = super::super::tab_plugin_id(tab) {
                                if installed.is_some() {
                                    plugin(plugin_id)?;
                                } else if stored.is_none() {
                                    return None;
                                }
                            }
                            let page = stored?.page.as_ref()?;
                            let icon = match &page.icon {
                                TabIcon::Plugin { icon } => icon.clone(),
                                TabIcon::Monochrome { .. } => None,
                            };
                            (
                                stored
                                    .and_then(|row| row.title.clone())
                                    .unwrap_or_else(|| page.title.clone()),
                                icon,
                            )
                        }
                    };
                    (title, BarIcon::App { icon })
                }
            };
            Some(BarItem {
                entry: entry.clone(),
                label,
                icon,
                badge: bar_badge(entry, plugins, chat),
            })
        })
        .collect();
    BarViewModel {
        items,
        max_items: MAX_BAR_ITEMS,
        full: state.bar_full,
    }
}

/// 底栏角标：Agent 是主 Agent 会话的未读；应用是出错和可升级的插件数；其余为 0。
pub(crate) fn bar_badge(entry: &BarEntry, plugins: &PluginsViewModel, chat: &ChatViewModel) -> u32 {
    match entry {
        BarEntry::Agent => {
            let Some(OwnPrivateBotView::Ready {
                home_room: Some(room),
                ..
            }) = &chat.own_private_bot
            else {
                return 0;
            };
            chat.rooms
                .iter()
                .find(|row| &row.room_id == room)
                .map_or(0, |row| row.unread_count.min(u64::from(u32::MAX)) as u32)
        }
        BarEntry::Apps => {
            let broken = plugins.installed.as_ref().map_or(0, |installed| {
                installed
                    .plugins
                    .iter()
                    .filter(|plugin| {
                        plugin.install_failure.is_some()
                            || matches!(plugin.status, PluginState::Degraded { .. })
                    })
                    .count()
            });
            u32::try_from(broken + plugins.updatable.len()).unwrap_or(u32::MAX)
        }
        BarEntry::App { .. } => 0,
    }
}
