//! 失败的说明：按错误类别取文案，原始诊断只进“详情”，秒数统一格式。

use std::time::Duration;

use wonton_l10n::{Lang, l10n};
use wonton_tunnel::TunnelError;

use crate::l10n::CATALOG;

pub(crate) fn seconds(duration: Duration) -> f64 {
    let milliseconds = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
    milliseconds as f64 / 1_000.0
}

pub(super) fn summary_key(error: &TunnelError) -> &'static str {
    match error {
        TunnelError::Unauthorized => "home-failure-unauthorized",
        TunnelError::UpstreamUnavailable => "home-failure-upstream",
        TunnelError::Protocol { .. } => "home-failure-protocol",
        TunnelError::Closed => "home-tunnel-closed",
        TunnelError::TransportUnavailable { .. } => "home-failure-transport",
        _ => "home-failure-transport",
    }
}

pub(crate) fn summary(error: &TunnelError, lang: Lang) -> String {
    l10n!(CATALOG, lang, summary_key(error))
}

pub(crate) fn diagnostic(error: &TunnelError, lang: Lang) -> String {
    l10n!(
        CATALOG,
        lang,
        "home-tunnel-diagnostic",
        code = error.code(),
        error = error.to_string()
    )
}
