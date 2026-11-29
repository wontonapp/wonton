//! 页面元数据：缓存的页面、插件声明的页面，以及补标题。

use wonton_protocol::{
    CoreError, InstalledPlugin, PlacedTab, PluginsViewModel, TabIcon, TabLayout, TabPage, TabRef,
    TabState,
};

use super::super::{PagesState, StoredItem, StoredPage, bot, invalid};
use super::{checked_plugin_path, stored_url_item};
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;

pub(crate) fn page_from_metadata(
    state: &PagesState,

    placed: &PlacedTab,
    metadata: StoredPage,
    url: Option<String>,
    state_value: TabState,
    _plugins: &PluginsViewModel,
) -> TabPage {
    TabPage {
        title: metadata.title,
        icon: metadata.icon,
        url,
        layout: normalize_layout(metadata.layout),
        state: state_value,
        reload: state.reloads.get(placed).copied().unwrap_or_default(),
        native: None,
        opens_in_browser: false,
    }
}

pub(crate) fn metadata_for_plugin(
    plugin: &InstalledPlugin,
    page: Option<&str>,
) -> Option<StoredPage> {
    let Some(page) = page else {
        // 网页入口（`webui`）和外部网页（`link`）都没有声明的页面，行就是整个插件。
        return (plugin.web_url.is_some() || plugin.link_url.is_some()).then(|| StoredPage {
            plugin_title: plugin.title.clone(),
            title: plugin.title.clone(),
            icon: TabIcon::Plugin {
                icon: plugin.icon.clone(),
            },
            layout: TabLayout::Inset,
        });
    };
    let page = plugin.tabs.iter().find(|tab| tab.id == page)?;
    Some(StoredPage {
        plugin_title: plugin.title.clone(),
        title: page.title.clone(),
        icon: TabIcon::Monochrome {
            icon: page.icon.clone(),
            selected: page.icon_selected.clone(),
        },
        layout: normalize_layout(page.layout),
    })
}

/// 钉页面上来的带用户起的名字；候选页来的没有，按插件或域名补。
pub(crate) fn stored_item_with_title(
    state: &PagesState,
    tab: &TabRef,
    plugins: &PluginsViewModel,
    title: Option<String>,
) -> Result<StoredItem, CoreError> {
    match tab {
        TabRef::Rooms | TabRef::Inbox => {
            Err(invalid(&l10n!(CATALOG, language(), "tabs-view-not-a-page")))
        }
        // Bot 网页和分享页的地址还不由核心给（壳拿到的是空地址），标题先按缓存的走。
        TabRef::SharedApp { plugin_id, .. } => Ok(StoredItem {
            tab: tab.clone(),
            page: Some(StoredPage {
                plugin_title: plugin_id.clone(),
                title: plugin_id.clone(),
                icon: TabIcon::Plugin { icon: None },
                layout: TabLayout::Inset,
            }),
        }),
        TabRef::Widget { .. } => Err(invalid(&l10n!(
            CATALOG,
            language(),
            "tabs-widget-not-pinnable"
        ))),
        TabRef::Bot { .. } => bot::stored_item(state, tab, title),
        TabRef::Url { url } => stored_url_item(tab, url, title),
        TabRef::PluginPath { plugin_id, path: _ } => {
            let installed = plugins
                .installed
                .as_ref()
                .ok_or_else(|| CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "tabs-view-plugin-list-not-ready"),
                })?;
            let plugin = installed
                .plugins
                .iter()
                .find(|plugin| plugin.id == *plugin_id)
                .ok_or_else(|| invalid(&l10n!(CATALOG, language(), "tabs-view-unknown-plugin")))?;
            Ok(StoredItem {
                // 手填的路径必须留在插件网站里（ADR-0052）。
                tab: checked_plugin_path(tab, plugin)?,
                page: Some(StoredPage {
                    plugin_title: plugin.title.clone(),
                    title: title.unwrap_or_else(|| plugin.title.clone()),
                    icon: TabIcon::Plugin {
                        icon: plugin.icon.clone(),
                    },
                    layout: TabLayout::Inset,
                }),
            })
        }
        // MCP Apps 宿主页只随 Bot 钉页出现（核心拉账号数据时建），不从这里手动打开。
        TabRef::UiResource { .. } => {
            Err(invalid(&l10n!(CATALOG, language(), "tabs-view-not-a-page")))
        }
        TabRef::Plugin { plugin_id, page } => {
            let Some(installed) = plugins.installed.as_ref() else {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "tabs-view-plugin-list-not-ready"),
                });
            };
            let Some(plugin) = installed
                .plugins
                .iter()
                .find(|plugin| plugin.id == *plugin_id)
            else {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-unknown-plugin"
                )));
            };
            let Some(mut metadata) = metadata_for_plugin(plugin, page.as_deref()) else {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-plugin-no-page"
                )));
            };
            if let Some(title) = title {
                metadata.title = title;
            }
            Ok(StoredItem {
                tab: tab.clone(),
                page: Some(metadata),
            })
        }
    }
}

pub(crate) fn normalize_layout(layout: TabLayout) -> TabLayout {
    if layout == TabLayout::Other {
        TabLayout::Inset
    } else {
        layout
    }
}
