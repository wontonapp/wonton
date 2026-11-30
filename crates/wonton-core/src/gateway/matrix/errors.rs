//! Matrix 格式的错误响应：客户端 SDK 按 `errcode` 认类别。

use axum::Json;
use axum::response::{IntoResponse, Response};
use hyper::StatusCode;
use hyper::header::{HeaderName, HeaderValue};
use serde_json::json;
use wonton_protocol::{GATEWAY_REFUSAL_HEADER, GatewayRefusal};

use super::super::pages;

pub(super) const KIND_UNAVAILABLE: &str = "matrix_unavailable";
pub(super) const UNAVAILABLE: &str = "核心没有接入 Tuwunel";

pub(crate) fn matrix_error(
    status: StatusCode,
    errcode: &str,
    kind: &'static str,
    message: &str,
) -> Response {
    let mut response =
        (status, Json(json!({"errcode": errcode, "error": message}))).into_response();
    response
        .headers_mut()
        .insert(pages::ERROR_HEADER, HeaderValue::from_static(kind));
    response
}

/// 网关拒绝的响应（ADR-0045 的“网关管房间规则”）：403，`errcode` 写明 [`GatewayRefusal`]（`x-wonton-error` 照旧），
/// SDK 拿到 403 不会重试。`errcode` 用自定义码是因为 Matrix SDK 读不到响应头，只能靠 `errcode` 认类别。
pub(crate) fn refusal(refusal: GatewayRefusal, message: &str) -> Response {
    let mut response = (
        StatusCode::FORBIDDEN,
        Json(json!({"errcode": refusal.errcode(), "error": message})),
    )
        .into_response();
    response.headers_mut().insert(
        HeaderName::from_static(GATEWAY_REFUSAL_HEADER),
        HeaderValue::from_static(refusal.as_str()),
    );
    response
}
