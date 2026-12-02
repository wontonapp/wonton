use super::view;
use super::{entry_plugin_id, invalid, metadata_for_plugin, tab_plugin_id};
use serde::{Deserialize, Serialize};
use wonton_protocol::{
    BarEntry, LayoutSettings, MyAppEntry, MyAppRef, PagesFailure, PanelEntry, TabIcon, TabLayout,
    TabRef, default_bar,
};

mod entry;
mod rules;
mod server;
mod store;

pub(super) use self::entry::{bar_plugin_id, entry_tab, stored_app};
use self::rules::{check_url, is_https_url};
pub(super) use self::rules::{sanitize_bar, validate_panel};
pub(super) use self::server::{adopt_layout, normalize_for_server, overwrite_layout};
pub(super) use self::store::{LAYOUT_FILE, default_file, file_problem, persist, read_file};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct LayoutFile {
    pub(super) server_id: Option<String>,
    pub(super) my_apps: Vec<StoredApp>,
    /// 区分尚未收到首份插件列表和用户有意保留的空列表；只存本机缓存。
    #[serde(default = "auto_add_default")]
    pub(super) my_apps_initialized: bool,
    /// 新装的应用自动加到末尾。
    #[serde(default = "auto_add_default")]
    pub(super) auto_add: bool,
    /// 主聊天页下拉面板里的页面，按显示顺序（ADR-0052）。
    #[serde(default)]
    pub(super) panel: Vec<PanelEntry>,
    /// 底栏的成员和顺序（ADR-0126）；缺这一项（老安装）时是默认的 Agent、应用。
    #[serde(default = "default_bar")]
    pub(super) bar: Vec<BarEntry>,
}

#[derive(Clone)]
pub(super) struct LayoutReadError {
    pub(super) reason: PagesFailure,
    pub(super) message: String,
}

/// 栈里的一页：哪个页面，和它的标题图标缓存。
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct StoredItem {
    pub(super) tab: TabRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) page: Option<StoredPage>,
}

/// 我的应用里的一条。
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct StoredApp {
    pub(super) app: MyAppRef,
    /// 用户改过的名字。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) title: Option<String>,
    /// 单独加进来的页面行（插件里的某一页、公网网页）：插件不在、列表没读到时靠它显示。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) page: Option<StoredPage>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct StoredPage {
    pub(super) plugin_title: String,
    pub(super) title: String,
    pub(super) icon: TabIcon,
    pub(super) layout: TabLayout,
}

impl LayoutFile {
    /// 账号数据里的一份：我的应用、主面板和底栏。本机文件里多出来的缓存（页面标题图标）不进账号数据。
    pub(super) fn layout(&self) -> LayoutSettings {
        LayoutSettings {
            my_apps: self
                .my_apps
                .iter()
                .map(|entry| MyAppEntry {
                    app: entry.app.clone(),
                    title: entry.title.clone(),
                })
                .collect(),
            auto_add: self.auto_add,
            panel: self.panel.clone(),
            // 底栏由这个核心改，也写回账号数据（`MANAGED_LAYOUT_KEYS`）。
            bar: self.bar.clone(),
        }
    }

    /// 这个插件在我的应用里有没有行（插件行或它的页面行都算）。
    pub(super) fn has_plugin(&self, plugin_id: &str) -> bool {
        self.my_apps
            .iter()
            .any(|entry| super::entry_plugin_id(entry) == Some(plugin_id))
    }

    /// 有没有插件级的那一行（它才盖住插件的全部页面）。
    pub(super) fn has_plugin_row(&self, plugin_id: &str) -> bool {
        self.my_apps.iter().any(
            |entry| matches!(&entry.app, MyAppRef::Plugin { plugin_id: id } if id == plugin_id),
        )
    }

    /// 这一行在不在，返回下标。
    pub(super) fn position(&self, app: &MyAppRef) -> Option<usize> {
        self.my_apps.iter().position(|entry| &entry.app == app)
    }
}

fn auto_add_default() -> bool {
    true
}
