use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use hyper::StatusCode;
use hyper::header::{HeaderName, HeaderValue};
use wonton_protocol::{FileFailure, FileId};

use super::{TUS_RESUMABLE, UPLOAD_LENGTH, UPLOAD_OFFSET};
use crate::files::Failure;
use crate::l10n;
use crate::plugin::languages::Languages;

/// tus 客户端必带的头。客户端核心在 Rust 里发请求，WebView 里的跨站请求带不上它（ADR-0020 的“鉴权”）。
pub(super) fn check_tus(req: &Request, langs: &Languages) -> Result<(), Failure> {
    let version = req.headers().get(TUS_RESUMABLE);
    if version.is_some_and(|value| value.as_bytes() == b"1.0.0") {
        return Ok(());
    }
    Err(Failure::new(
        FileFailure::InvalidInput,
        l10n::text(langs, "files-tusd-required", &[]),
    ))
}

pub(super) fn already_finished(langs: &Languages, id: &FileId) -> Failure {
    Failure::new(
        FileFailure::InvalidInput,
        l10n::text(
            langs,
            "files-upload-finished",
            &[("id", id.as_str().into())],
        ),
    )
}

pub(super) fn header_u64(response: &Response, name: &str) -> Option<u64> {
    response.headers().get(name)?.to_str().ok()?.parse().ok()
}

/// 已经放好的上传再问进度：tusd 那边已经没有它了。
pub(super) fn finished_response(size: u64) -> Response {
    let headers: [(HeaderName, HeaderValue); 4] = [
        (
            HeaderName::from_static(TUS_RESUMABLE),
            HeaderValue::from_static("1.0.0"),
        ),
        (
            HeaderName::from_static(UPLOAD_OFFSET),
            HeaderValue::from(size),
        ),
        (
            HeaderName::from_static(UPLOAD_LENGTH),
            HeaderValue::from(size),
        ),
        (
            hyper::header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ),
    ];
    let mut response = StatusCode::OK.into_response();
    response.headers_mut().extend(headers);
    response
}

pub(super) fn cancelled_response() -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        HeaderName::from_static(TUS_RESUMABLE),
        HeaderValue::from_static("1.0.0"),
    );
    response
}
