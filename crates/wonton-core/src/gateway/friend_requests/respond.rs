use axum::response::{Html, IntoResponse, Response};
use hyper::{StatusCode, header};

use super::super::pages::{ERROR_HEADER, escape, layout};
use super::entry::{PATH, REFRESH_SECS};
use crate::l10n;
use crate::plugin::languages::Languages;

pub(super) fn reply(
    status: StatusCode,
    kind: &'static str,
    text: String,
    langs: &Languages,
) -> Response {
    let title = l10n::text(langs, "gateway-friend-request-title", &[]);
    let body = format!(
        "<h1>{title}</h1><p>{text}</p><p class=\"muted\"><a href=\"{PATH}\">{again}</a></p>",
        title = escape(&title),
        text = escape(&text),
        again = escape(&l10n::text(langs, "gateway-friend-request-again", &[])),
    );
    let mut response = (status, Html(layout(&title, &body, langs))).into_response();
    response
        .headers_mut()
        .insert(ERROR_HEADER, header::HeaderValue::from_static(kind));
    response
}

pub(super) fn page(status: StatusCode, body: String, langs: &Languages, refresh: bool) -> Response {
    let title = l10n::text(langs, "gateway-friend-request-title", &[]);
    let body = if refresh {
        format!("<meta http-equiv=\"refresh\" content=\"{REFRESH_SECS}\">{body}")
    } else {
        body
    };
    (status, Html(layout(&title, &body, langs))).into_response()
}
