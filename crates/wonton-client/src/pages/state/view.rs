//! 还没拿到数据时的空视图和默认底栏。

use wonton_protocol::{BarIcon, BarItem, BarViewModel, MAX_BAR_ITEMS, default_bar};

use super::*;

pub(in crate::pages) fn empty_view() -> PagesViewModel {
    PagesViewModel {
        tab: BarEntry::Agent,
        bar: default_bar_view(),
        stack: Vec::new(),
        uninstalled: Vec::new(),
        problem: None,
        sync_stale: false,
        bot_pin_consents: Vec::new(),
        my_app_candidates: Vec::new(),
        auto_add: true,
        panel: Vec::new(),
        panel_candidates: Vec::new(),
        panel_selected: None,
        media_prompt: None,
    }
}

/// 还没拿到任何数据时的底栏：默认两项，没有角标。
fn default_bar_view() -> BarViewModel {
    let items = default_bar()
        .into_iter()
        .map(|entry| {
            let (label, icon) = match entry {
                BarEntry::Agent => (l10n!(CATALOG, language(), "tabs-bar-agent"), BarIcon::Agent),
                BarEntry::Apps => (l10n!(CATALOG, language(), "tabs-bar-apps"), BarIcon::Apps),
                BarEntry::App { .. } => unreachable!("the default bar has no app items"),
            };
            BarItem {
                entry,
                label,
                icon,
                badge: 0,
            }
        })
        .collect();
    BarViewModel {
        items,
        max_items: MAX_BAR_ITEMS,
        full: false,
    }
}
