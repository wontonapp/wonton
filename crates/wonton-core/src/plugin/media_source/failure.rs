use hyper::StatusCode;
use hyper::header::{self, HeaderMap, HeaderValue};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wonton_protocol::media::{MediaFailure, MediaFailureCode};

use super::Reply;
use super::client::Raw;

pub(super) fn to_json(body: &impl Serialize) -> Reply<Vec<u8>> {
    serde_json::to_vec(body).map_err(|e| {
        failure(
            MediaFailureCode::Protocol,
            format!("请求体写不成 JSON：{e}"),
        )
    })
}

pub(super) fn decode<T: DeserializeOwned>(raw: &Raw) -> Reply<T> {
    if !raw.status.is_success() {
        return Err(problem(raw));
    }
    serde_json::from_slice(&raw.body).map_err(|e| {
        failure(
            MediaFailureCode::Protocol,
            format!(
                "HTTP {} 的响应不是约定的形状：{e}：{}",
                raw.status,
                snippet(&raw.body)
            ),
        )
    })
}

pub(crate) fn failure(code: MediaFailureCode, message: impl Into<String>) -> MediaFailure {
    MediaFailure {
        code,
        message: message.into(),
        retry_after_secs: None,
    }
}

/// 提供方回的失败：读得成信封就照它，读不成按状态码归类、带上一小段原文。限速的等多久，信封没写就看
/// `Retry-After`。
pub(super) fn problem(raw: &Raw) -> MediaFailure {
    failure_from(raw.status, &raw.headers, &raw.body)
}

pub(crate) fn failure_from(status: StatusCode, headers: &HeaderMap, body: &[u8]) -> MediaFailure {
    let mut failure = serde_json::from_slice::<MediaFailure>(body).unwrap_or_else(|_| {
        failure(
            code_for_status(status),
            format!("HTTP {status}：{}", snippet(body)),
        )
    });
    if failure.code == MediaFailureCode::RateLimited && failure.retry_after_secs.is_none() {
        failure.retry_after_secs = headers.get(header::RETRY_AFTER).and_then(retry_after_secs);
    }
    failure
}

/// 只认秒数写法；HTTP 日期写法交给退避表的默认值。
fn retry_after_secs(value: &HeaderValue) -> Option<u32> {
    value.to_str().ok()?.trim().parse().ok()
}

/// 没有信封时按状态码归类。401 是上游凭据失效（不退避，要重新登录），404 是条目不在了。
fn code_for_status(status: StatusCode) -> MediaFailureCode {
    match status {
        StatusCode::UNAUTHORIZED => MediaFailureCode::AuthenticationRequired,
        StatusCode::FORBIDDEN => MediaFailureCode::PermissionDenied,
        StatusCode::NOT_FOUND | StatusCode::GONE => MediaFailureCode::MediaGone,
        StatusCode::UNSUPPORTED_MEDIA_TYPE | StatusCode::NOT_ACCEPTABLE => {
            MediaFailureCode::UnsupportedByDevice
        }
        StatusCode::TOO_MANY_REQUESTS => MediaFailureCode::RateLimited,
        StatusCode::INSUFFICIENT_STORAGE | StatusCode::PAYLOAD_TOO_LARGE => {
            MediaFailureCode::ServerStorageFull
        }
        status if status.is_server_error() => MediaFailureCode::UpstreamError,
        _ => MediaFailureCode::Protocol,
    }
}

pub(super) fn snippet(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    match text.char_indices().nth(200) {
        None => text.into_owned(),
        Some((index, _)) => format!("{}…", &text[..index]),
    }
}
