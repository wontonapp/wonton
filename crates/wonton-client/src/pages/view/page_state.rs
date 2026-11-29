//! 一页的加载状态和加载失败的详情。

use wonton_protocol::{InstalledPlugin, PlacedTab, PluginState, TabLoadFailure, TabState};

use super::super::PagesState;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;

pub(crate) fn page_state(
    state: &PagesState,
    placed: &PlacedTab,
    plugin: &InstalledPlugin,
    has_url: bool,
) -> TabState {
    if !has_url {
        return TabState::PageRemoved;
    }
    if matches!(plugin.status, PluginState::Stopped) {
        return TabState::Stopped;
    }
    if let Some((failure, status)) = state.failures.get(placed) {
        return TabState::LoadFailed {
            failure: *failure,
            status: *status,
            details: load_failed_details(*failure, *status),
        };
    }
    match &plugin.status {
        PluginState::Installing => TabState::Starting,
        PluginState::Stopped => TabState::Stopped,
        PluginState::Running { .. } => TabState::Ready,
        // 待配置时网页照常，只是插件的工具不能调。
        PluginState::NeedsConfiguration => TabState::Ready,
        PluginState::Upgrading => TabState::Upgrading,
        PluginState::Uninstalling => TabState::Uninstalling,
        PluginState::Degraded { reason } => TabState::Failed {
            reason: reason.clone(),
        },
        PluginState::Unknown => TabState::Unknown,
    }
}

/// 出错页默认收起的"详情"：核心按 App 语言写，HTTP 错误码收在里面（ADR-0032）。没拿到响应
/// 就没有错误码可写，交回空，壳保持只显示错误码的原样。
pub(crate) fn load_failed_details(failure: TabLoadFailure, status: Option<u16>) -> Option<String> {
    match (failure, status) {
        (TabLoadFailure::Transport, _) => {
            Some(l10n!(CATALOG, language(), "tabs-load-details-transport"))
        }
        (TabLoadFailure::PluginNotReady, Some(code)) => Some(l10n!(
            CATALOG,
            language(),
            "tabs-load-details-not-ready",
            code = code.to_string()
        )),
        (TabLoadFailure::Upstream, Some(code)) => Some(l10n!(
            CATALOG,
            language(),
            "tabs-load-details-upstream",
            code = code.to_string()
        )),
        (TabLoadFailure::PluginNotReady, None) | (TabLoadFailure::Upstream, None) => None,
    }
}
