//! `TabRef` 和 `PlacedTab` 的小工具。

use wonton_protocol::{PlacedTab, TabRef};

/// 这个实例指的是哪个页面。PlacedTab 在 protocol 里，这里放个取值的自由函数。
pub(crate) fn placed_tab_ref(placed: &PlacedTab) -> &TabRef {
    match placed {
        PlacedTab::Page { tab } | PlacedTab::Content { tab } | PlacedTab::Panel { tab, .. } => tab,
    }
}

/// 是网页的页面：插件页、插件里的某一页、公网网页、朋友分享的插件页。加载失败和重新加载都按网页处理。
pub(crate) fn is_web_page(tab: &TabRef) -> bool {
    matches!(
        tab,
        TabRef::Plugin { .. }
            | TabRef::PluginPath { .. }
            | TabRef::UiResource { .. }
            | TabRef::Bot { .. }
            | TabRef::Url { .. }
            | TabRef::SharedApp { .. }
            | TabRef::Widget { .. }
    )
}
