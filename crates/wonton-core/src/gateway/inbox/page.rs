//! 条目页面：令牌换页面字节，带 CSP。

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::response::Response;
use hyper::StatusCode;
use serde::Deserialize;

use super::super::Gateway;
use super::super::api::error_response;
use super::access::inbox;
use super::error::fail;
use crate::inbox::policy;

#[derive(Deserialize)]
pub(super) struct PageQuery {
    token: String,
}

pub(super) async fn page(
    State(gateway): State<Arc<Gateway>>,
    Query(query): Query<PageQuery>,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let Some(id) = inbox
        .page_tokens()
        .resolve(&query.token, crate::inbox::now_ms())
    else {
        return error_response(StatusCode::NOT_FOUND, "not_found", "页面令牌过期了");
    };
    match inbox.page_bytes(&id) {
        Ok(Some((bytes, csp))) => Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/html; charset=utf-8")
            .header("content-security-policy", csp)
            .header("x-content-type-options", "nosniff")
            .body(axum::body::Body::from(bytes))
            .unwrap_or_else(|_| {
                error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "页面没发出去",
                )
            }),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "not_found", "没有页面"),
        Err(error) => fail(error),
    }
}

/// 页面 CSP 的默认策略：空名单断网。
#[allow(dead_code)]
fn empty_page_csp() -> String {
    policy(&[])
}
