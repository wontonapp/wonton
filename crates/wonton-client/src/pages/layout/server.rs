//! 服务器上的账号数据：换服务器时清掉插件行，收下服务器那整份，写回时只换认识的键。

use super::*;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;
use wonton_protocol::{LayoutSettings, MAX_PANEL_PAGES, default_bar};

pub(in crate::pages) fn normalize_for_server(file: &mut LayoutFile, server_id: Option<String>) {
    let Some(server_id) = server_id else { return };
    if file.server_id.as_ref() != Some(&server_id) {
        file.my_apps_initialized = false;
    }
    if file.server_id.as_ref().is_some_and(|old| old != &server_id) {
        // 插件和插件里的页面绑在上一台服务器上；公网网页和服务器无关，留着。
        file.my_apps
            .retain(|entry| entry_plugin_id(entry).is_none());
        file.bar.retain(|entry| bar_plugin_id(entry).is_none());
        if file.bar.is_empty() {
            file.bar = default_bar();
        }
        file.panel.clear();
    }
    file.server_id = Some(server_id);
}

/// 收下服务器上的账号数据：整个换成服务器这份，本机的页面标题图标缓存留下。
/// 配置坏了（缺缓存的页面行、重页、非 https）整个不收，返回原因。
pub(in crate::pages) fn adopt_layout(
    file: &mut LayoutFile,
    settings: LayoutSettings,
) -> Result<(), String> {
    let mut my_apps = Vec::with_capacity(settings.my_apps.len());
    for entry in settings.my_apps {
        let page = match &entry.app {
            MyAppRef::Page { tab } => {
                check_url(tab)?;
                let cached = file
                    .my_apps
                    .iter()
                    .find_map(|old| (old.app == entry.app).then(|| old.page.clone()).flatten());
                if matches!(tab, TabRef::Plugin { .. }) && cached.is_none() {
                    return Err(l10n!(
                        CATALOG,
                        language(),
                        "tabs-config-plugin-page-incomplete"
                    ));
                }
                cached
            }
            MyAppRef::Plugin { .. } => None,
        };
        my_apps.push(StoredApp {
            app: entry.app,
            title: entry.title,
            page,
        });
    }
    validate_panel(&settings.panel, MAX_PANEL_PAGES)?;
    let mut bar = settings.bar;
    sanitize_bar(&mut bar);
    *file = LayoutFile {
        server_id: file.server_id.clone(),
        my_apps,
        my_apps_initialized: true,
        auto_add: settings.auto_add,
        panel: settings.panel,
        bar,
    };
    Ok(())
}

/// 这个核心管的几块；别的键（更新版 App 存的）原样留着。
const MANAGED_LAYOUT_KEYS: [&str; 4] = ["my_apps", "auto_add", "panel", "bar"];

/// 把本机的配置写进账号数据的原文：只换认识的几块，别的键（更新版 App 存的）原样留下。
pub(in crate::pages) fn overwrite_layout(
    raw: &mut serde_json::Map<String, serde_json::Value>,
    settings: &LayoutSettings,
) {
    let value =
        serde_json::to_value(settings).expect("the layout settings only have serializable fields");
    for key in MANAGED_LAYOUT_KEYS {
        raw.remove(key);
        if let Some(value) = value.get(key) {
            raw.insert(key.to_owned(), value.clone());
        }
    }
}
