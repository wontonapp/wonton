//! 收件箱错误转 HTTP 响应。

use axum::response::Response;
use hyper::StatusCode;

use super::super::api::error_response;
use crate::inbox::InboxError;

pub(super) fn fail(error: InboxError) -> Response {
    error_response(
        StatusCode::from_u16(error.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        error.kind(),
        &error.to_string(),
    )
}
