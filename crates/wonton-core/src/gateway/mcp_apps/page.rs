use axum::response::Html;
use serde_json::{Value, json};

use super::Gateway;
use crate::l10n;

pub(crate) const HOST_PAGE: &str = include_str!("host.html");

pub(crate) fn host_page(gateway: &Gateway, payload: Value) -> Html<String> {
    let langs = gateway.plugins.owner_languages();
    let texts = json!({
        "loading": l10n::text(&langs, "mcp-app-loading", &[]),
        "failed": l10n::text(&langs, "mcp-app-page-failed", &[]),
        "retry": l10n::text(&langs, "mcp-app-retry", &[]),
    });
    let mut page = json!({ "app": payload, "texts": texts }).to_string();
    page = page.replace('<', "\\u003c");
    Html(HOST_PAGE.replace("__PAYLOAD__", &page))
}

pub(crate) fn error_page(gateway: &Gateway, message: &str) -> Html<String> {
    let langs = gateway.plugins.owner_languages();
    let retry = l10n::text(&langs, "mcp-app-retry", &[]);
    let body = format!(
        "<p>{}</p><button onclick=\"location.reload()\">{}</button>",
        escape(message),
        escape(&retry),
    );
    host_page(gateway, json!({"error": body}))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
