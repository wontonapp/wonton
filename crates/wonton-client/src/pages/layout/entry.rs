//! 加一行时算它的元数据：插件行、插件页和公网网页的检查与缓存。

use super::*;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;
use wonton_protocol::{CoreError, TabIcon, TabLayout};

pub(in crate::pages) fn entry_tab(entry: &StoredApp) -> TabRef {
    match &entry.app {
        MyAppRef::Plugin { .. } => TabRef::Rooms,
        MyAppRef::Page { tab } => tab.clone(),
    }
}

/// 底栏项绑在哪台服务器的插件上：公网网页和两个内置项不绑。
pub(in crate::pages) fn bar_plugin_id(entry: &BarEntry) -> Option<&str> {
    match entry {
        BarEntry::Agent | BarEntry::Apps => None,
        BarEntry::App {
            app: MyAppRef::Plugin { plugin_id },
        } => Some(plugin_id),
        BarEntry::App {
            app: MyAppRef::Page { tab },
        } => super::tab_plugin_id(tab),
    }
}

/// 加一行时的元数据：插件行不用缓存，页面行按插件或网址算标题和图标。
pub(in crate::pages) fn stored_app(
    app: &MyAppRef,
    plugins: &wonton_protocol::PluginsViewModel,
    title: Option<String>,
) -> Result<StoredApp, CoreError> {
    let page = match app {
        MyAppRef::Plugin { plugin_id } => {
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
            if plugin.web_url.is_none() && plugin.bot_user_id.is_none() && plugin.link_url.is_none()
            {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-plugin-not-openable"
                )));
            }
            // 插件行也存一份元数据：列表没读到时侧边栏照常显示这行。
            Some(StoredPage {
                plugin_title: plugin.title.clone(),
                title: plugin.title.clone(),
                icon: TabIcon::Plugin {
                    icon: plugin.icon.clone(),
                },
                layout: TabLayout::Inset,
            })
        }
        MyAppRef::Page { tab } => {
            check_page_tab(tab, plugins)?;
            Some(page_metadata(tab, plugins, title.clone())?)
        }
    };
    Ok(StoredApp {
        app: app.clone(),
        title,
        page,
    })
}

/// 页面行必须是插件页、插件里的某一页或 `https://` 公网网页。
pub(super) fn check_page_tab(
    tab: &TabRef,
    plugins: &wonton_protocol::PluginsViewModel,
) -> Result<(), CoreError> {
    match tab {
        TabRef::Url { url } => {
            if !is_https_url(url) {
                return Err(invalid(&l10n!(CATALOG, language(), "panel-pin-not-https")));
            }
            Ok(())
        }
        TabRef::Plugin { plugin_id, page } => {
            let plugin = plugins
                .installed
                .as_ref()
                .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
                .ok_or_else(|| invalid(&l10n!(CATALOG, language(), "tabs-view-unknown-plugin")))?;
            if plugin.web_url.is_none() && plugin.link_url.is_none() {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-plugin-no-page"
                )));
            }
            if let Some(page) = page
                && !plugin.tabs.iter().any(|declared| declared.id == *page)
            {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-plugin-no-page"
                )));
            }
            Ok(())
        }
        TabRef::PluginPath { plugin_id, .. } => {
            let plugin = plugins
                .installed
                .as_ref()
                .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
                .ok_or_else(|| invalid(&l10n!(CATALOG, language(), "tabs-view-unknown-plugin")))?;
            if plugin.web_url.is_none() {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-view-plugin-no-page"
                )));
            }
            // 手填的路径必须留在插件网站里（ADR-0052）。
            super::view::checked_plugin_path(tab, plugin)?;
            Ok(())
        }
        _ => Err(invalid(&l10n!(CATALOG, language(), "tabs-view-not-a-page"))),
    }
}

/// 页面行的缓存元数据。
pub(super) fn page_metadata(
    tab: &TabRef,
    plugins: &wonton_protocol::PluginsViewModel,
    title: Option<String>,
) -> Result<StoredPage, CoreError> {
    match tab {
        TabRef::Url { url } => {
            let host = url
                .parse::<url::Url>()
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_else(|| url.clone());
            Ok(StoredPage {
                plugin_title: host.clone(),
                title: title.unwrap_or(host),
                icon: TabIcon::Plugin { icon: None },
                layout: TabLayout::Inset,
            })
        }
        TabRef::Plugin { plugin_id, page } => {
            let plugin = plugins
                .installed
                .as_ref()
                .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
                .expect("checked by check_page_tab");
            let fresh = super::metadata_for_plugin(plugin, page.as_deref())
                .ok_or_else(|| invalid(&l10n!(CATALOG, language(), "tabs-view-plugin-no-page")))?;
            Ok(StoredPage {
                title: title.unwrap_or(fresh.title),
                ..fresh
            })
        }
        TabRef::PluginPath { plugin_id, path } => {
            let plugin = plugins
                .installed
                .as_ref()
                .and_then(|list| list.plugins.iter().find(|plugin| plugin.id == *plugin_id))
                .expect("checked by check_page_tab");
            Ok(StoredPage {
                plugin_title: plugin.title.clone(),
                title: title.unwrap_or_else(|| super::view::path_title(path)),
                icon: TabIcon::Plugin {
                    icon: plugin.icon.clone(),
                },
                layout: TabLayout::Inset,
            })
        }
        _ => Err(invalid(&l10n!(CATALOG, language(), "tabs-view-not-a-page"))),
    }
}
