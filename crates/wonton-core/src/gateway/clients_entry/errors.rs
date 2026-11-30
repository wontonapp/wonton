use axum::response::Response;
use hyper::StatusCode;

use super::super::pages;
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::Route;

pub(super) fn entry_closed(langs: &Languages, format: pages::Format) -> Response {
    pages::error(
        StatusCode::FORBIDDEN,
        "entry_closed",
        &l10n::text(langs, "gateway-entry-closed", &[]),
        langs,
        format,
    )
}

pub(in crate::gateway) fn unavailable(langs: &Languages, format: pages::Format) -> Response {
    deny(
        StatusCode::SERVICE_UNAVAILABLE,
        "plugin_unavailable",
        "gateway-entry-state-unavailable",
        langs,
        format,
    )
}

/// 入口上的错误页：类别在响应头里，文案四种语言（ADR-0021）。
pub(super) fn deny(
    status: StatusCode,
    kind: &'static str,
    key: &str,
    langs: &Languages,
    format: pages::Format,
) -> Response {
    pages::error(status, kind, &l10n::text(langs, key, &[]), langs, format)
}

pub(super) fn plugin_unavailable(
    route: &Route,
    langs: &Languages,
    format: pages::Format,
) -> Response {
    pages::error(
        StatusCode::SERVICE_UNAVAILABLE,
        "plugin_unavailable",
        &l10n::text(
            langs,
            "gateway-app-not-ready",
            &[("id", route.id.as_str().into())],
        ),
        langs,
        format,
    )
}
