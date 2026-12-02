//! 底栏、面板和网址的配置规矩：超长、重页，以及只收 `https://`。

use super::*;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;
use wonton_protocol::{MAX_BAR_ITEMS, PanelEntry, TabRef, default_bar};

/// 底栏的容错：别的设备存的栏可能超长、重复或成空表。超出的丢掉、重复的只留第一个，空了落默认。
/// 读本机文件和收账号数据都先过它，再 [`wonton_protocol::check_bar`]。
pub(in crate::pages) fn sanitize_bar(bar: &mut Vec<BarEntry>) {
    let mut kept: Vec<BarEntry> = Vec::new();
    for entry in bar.drain(..) {
        if !kept.contains(&entry) && kept.len() < MAX_BAR_ITEMS as usize {
            kept.push(entry);
        }
    }
    *bar = if kept.is_empty() { default_bar() } else { kept };
}

/// 我的应用和面板共用的配置规矩：不超上限、没有重页。账号数据也用这份。
pub(in crate::pages) fn validate_panel(panel: &[PanelEntry], max: usize) -> Result<(), String> {
    if panel.len() > max {
        return Err(l10n!(
            CATALOG,
            language(),
            "panel-config-too-many",
            count = max
        ));
    }
    let mut seen = Vec::new();
    for entry in panel {
        if seen.contains(&entry.tab) {
            return Err(l10n!(CATALOG, language(), "panel-config-duplicate"));
        }
        seen.push(entry.tab.clone());
        check_url(&entry.tab)?;
    }
    Ok(())
}

/// 存下来的公网网页也只收 `https://`（ADR-0052），本机文件和账号数据都查。
pub(super) fn check_url(tab: &TabRef) -> Result<(), String> {
    if let TabRef::Url { url } = tab
        && !is_https_url(url)
    {
        return Err(l10n!(CATALOG, language(), "panel-pin-not-https"));
    }
    Ok(())
}

pub(super) fn is_https_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| parsed.scheme() == "https")
}
