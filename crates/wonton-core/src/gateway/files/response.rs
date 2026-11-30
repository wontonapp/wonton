//! 错误信封：`{"error": …}` 和 `X-Wonton-Error` 响应头。

use axum::response::{IntoResponse, Response};
use hyper::StatusCode;
use wonton_protocol::{FILE_ERROR_HEADER, FileError, FileErrorBody};

use crate::files::Failure;

/// 错误响应：`{"error": {"kind": …, "message": …}}` 和 `X-Wonton-Error`。
pub(in crate::gateway) fn failure(failure: &Failure) -> Response {
    let status = failure
        .kind
        .http_status()
        .and_then(|code| StatusCode::from_u16(code).ok())
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let body = FileErrorBody {
        error: FileError {
            kind: failure.kind,
            message: failure.message.clone(),
        },
    };
    (
        status,
        [(FILE_ERROR_HEADER, failure.kind.as_str())],
        axum::Json(body),
    )
        .into_response()
}

pub(in crate::gateway) fn respond(result: Result<Response, Failure>) -> Response {
    result.unwrap_or_else(|e| failure(&e))
}
