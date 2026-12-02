use std::sync::Arc;

use axum::extract::{Query, Request};
use axum::response::Response;
use hyper::{Method, StatusCode, header};

use super::super::Gateway;
use super::super::api::languages;
use super::Prefill;
use super::form::form;
use super::respond::reply;
use super::status::status;
use super::submit::submit;
use crate::l10n;

/// 表单和进度页的路径。
pub(super) const PATH: &str = "/_wonton/friend-request";
/// 进度页自己刷新的间隔。
pub(super) const REFRESH_SECS: u64 = 3;

/// 公开入口上的路径：根和请求页。
pub(in crate::gateway) fn is_public(path: &str) -> bool {
    path == "/" || path == PATH || path.starts_with(&format!("{PATH}/"))
}

/// 入口分过来的公开请求。
pub(in crate::gateway) async fn request(gateway: Arc<Gateway>, req: Request) -> Response {
    let langs = languages(req.headers());
    let path = req.uri().path().to_owned();
    match (req.method().clone(), path.as_str()) {
        (Method::GET | Method::HEAD, "/" | PATH) => {
            let prefill = Query::<Prefill>::try_from_uri(req.uri())
                .map(|Query(prefill)| prefill)
                .unwrap_or(Prefill { to: String::new() });
            form(&gateway, &langs, &prefill.to)
        }
        (Method::POST, PATH) => submit(gateway, req, langs).await,
        (Method::GET | Method::HEAD, path) if path.starts_with(&format!("{PATH}/")) => {
            let id = path.trim_start_matches(&format!("{PATH}/"));
            status(&gateway, &langs, id)
        }
        _ => {
            let mut response = reply(
                StatusCode::METHOD_NOT_ALLOWED,
                "invalid_method",
                l10n::text(&langs, "gateway-friend-request-invalid-method", &[]),
                &langs,
            );
            response
                .headers_mut()
                .insert(header::ALLOW, header::HeaderValue::from_static("GET, POST"));
            response
        }
    }
}
