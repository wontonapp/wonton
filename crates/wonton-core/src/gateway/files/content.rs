//! 字节：`GET`、`HEAD` 的内容和缩略图，`Range`、`ETag` 和响应头。

use axum::body::{Body, Bytes};
use axum::extract::{Extension, Path};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, StatusCode};
use tokio::io::AsyncReadExt;

use super::super::api::languages;
use super::guard::{Caller, outcome_of, parse_id};
use super::response::respond;
use crate::files::content::{Selection, attachment, select, served_type};
use crate::files::record::FileRecord;
use crate::files::resource::RemoteRequest;
use crate::files::share_fs::Opened;
use crate::files::{Content, Failure, FileEvent, device_label};
use crate::l10n;
use crate::plugin::languages::Languages;

/// 流式发文件时每次读这么多。
const CHUNK_BYTES: usize = 64 << 10;
const SANDBOX: (HeaderName, HeaderValue) = (
    header::CONTENT_SECURITY_POLICY,
    HeaderValue::from_static("sandbox"),
);

pub(super) async fn thumbnail(
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let langs = languages(&headers);
    let jpeg = async {
        let parsed = parse_id(&id, &langs)?;
        let record = caller.files.authorize(&parsed, &caller.who, &langs).await?;
        caller.files.thumbnail(&record, &langs).await
    };
    respond(jpeg.await.map(|jpeg| {
        let mut response = jpeg.into_response();
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
        let (name, value) = SANDBOX;
        headers.insert(name, value);
        response
    }))
}

/// 类型和附件的响应头。
fn presentation(headers: &mut HeaderMap, record: &FileRecord) {
    let (name, value) = SANDBOX;
    headers.insert(name, value);
    match served_type(&record.name, record.mime_type.as_deref()) {
        Some(mime) => {
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
        }
        None => {
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            );
            if let Ok(value) = HeaderValue::from_str(&attachment(&record.name)) {
                headers.insert(header::CONTENT_DISPOSITION, value);
            }
        }
    }
}

/// 转给插件的 `Range`：只转一段。多段时插件回 `multipart/byteranges`，响应头却写着文件的类型，客户端收到的内容就坏了；去掉
/// 就是从头下，这是 HTTP 允许的。
fn single_range(headers: &HeaderMap) -> Option<HeaderValue> {
    let range = headers.get(header::RANGE)?;
    let spec = range.to_str().ok()?.strip_prefix("bytes=")?;
    (!spec.contains(',')).then(|| range.clone())
}

/// 审计里这次下载的结果。416 没有传字节，不算下载成功。
fn download_outcome(served: &Result<(Response, Option<String>), Failure>) -> &'static str {
    match served {
        Ok((response, _)) if response.status() == StatusCode::RANGE_NOT_SATISFIABLE => {
            "range_not_satisfiable"
        }
        other => outcome_of(other),
    }
}

/// `GET`、`HEAD /_wonton/files/{id}/content`。下载写审计，`HEAD` 不写：它没有传字节。
pub(super) async fn content(
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let langs = languages(&headers);
    let range = single_range(&headers);
    let if_range = range.as_ref().and(headers.get(header::IF_RANGE)).cloned();
    let request = RemoteRequest {
        method: method.clone(),
        range,
        if_range,
    };
    let served = async {
        let parsed = parse_id(&id, &langs)?;
        let record = caller.files.authorize(&parsed, &caller.who, &langs).await?;
        let content = caller.files.content(&record, request, &langs).await?;
        let (mut response, range) = match content {
            Content::File(opened) => local_file(opened, &method, &headers, &langs).await,
            Content::Remote(upstream) => remote(upstream, &method),
            Content::Bytes(bytes) => in_memory(bytes, &method),
            Content::Unread { size } => (unread(size), None),
        };
        if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            // 没有内容，用不着说内容是什么。
            let (name, value) = SANDBOX;
            response.headers_mut().insert(name, value);
        } else {
            presentation(response.headers_mut(), &record);
        }
        Ok::<_, Failure>((response, range))
    }
    .await;
    if method == Method::GET {
        caller.files.audit(&FileEvent {
            event: "file_download",
            device: device_label(&caller.device),
            file: &id,
            range: served.as_ref().ok().and_then(|(_, range)| range.clone()),
            bots: None,
            outcome: download_outcome(&served),
        });
    }
    respond(served.map(|(response, _)| response))
}

/// 本地文件：按 `Range` 选一段流式发出。返回响应和发的字节范围。
async fn local_file(
    opened: Opened,
    method: &Method,
    request: &HeaderMap,
    langs: &Languages,
) -> (Response, Option<String>) {
    let Opened { file, snapshot } = opened;
    let etag = snapshot.etag();
    let size = snapshot.size;
    let text = |name: HeaderName| request.get(name).and_then(|value| value.to_str().ok());
    let selection = select(text(header::RANGE), text(header::IF_RANGE), &etag, size);
    let (status, start, length, content_range) = match selection {
        Selection::Full => (StatusCode::OK, 0, size, None),
        Selection::Part { start, end } => (
            StatusCode::PARTIAL_CONTENT,
            start,
            end - start + 1,
            Some(format!("bytes {start}-{end}/{size}")),
        ),
        Selection::Unsatisfiable => {
            let response = (
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{size}"))],
            )
                .into_response();
            return (response, None);
        }
    };
    let range = (length > 0).then(|| format!("{start}-{}", start + length - 1));
    let body = if *method == Method::HEAD {
        Body::empty()
    } else {
        file_stream(file, start, length, langs)
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    if let Ok(value) = HeaderValue::from_str(&etag) {
        headers.insert(header::ETAG, value);
    }
    if let Some(value) = content_range.and_then(|text| HeaderValue::from_str(&text).ok()) {
        headers.insert(header::CONTENT_RANGE, value);
    }
    (response, range)
}

/// 流式读文件的一段。读出错或者文件中途变短时响应体提前结束，客户端按 `Content-Length` 看得出没传完，用 `Range` 接着下。
fn file_stream(file: std::fs::File, start: u64, length: u64, langs: &Languages) -> Body {
    let shortened = l10n::text(langs, "files-stream-shortened", &[]);
    let state = (file, start, length, None::<tokio::fs::File>);
    Body::from_stream(stream::try_unfold(
        state,
        move |(std_file, start, left, opened)| {
            let shortened = shortened.clone();
            async move {
                let mut file = match opened {
                    Some(file) => file,
                    None => {
                        let mut file = tokio::fs::File::from_std(std_file.try_clone()?);
                        tokio::io::AsyncSeekExt::seek(&mut file, std::io::SeekFrom::Start(start))
                            .await?;
                        file
                    }
                };
                if left == 0 {
                    return Ok::<_, std::io::Error>(None);
                }
                let want = usize::try_from(left)
                    .unwrap_or(CHUNK_BYTES)
                    .min(CHUNK_BYTES);
                let mut chunk = vec![0u8; want];
                let read = file.read(&mut chunk).await?;
                if read == 0 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        shortened,
                    ));
                }
                chunk.truncate(read);
                Ok(Some((
                    Bytes::from(chunk),
                    (std_file, start, left - read as u64, Some(file)),
                )))
            }
        },
    ))
}

/// 插件内网地址的响应：只留说明这段字节的响应头。`Accept-Ranges` 只在插件支持时才有；弱 `ETag` 不转，`If-Range` 用不了它。
fn remote(upstream: hyper::Response<Body>, method: &Method) -> (Response, Option<String>) {
    let (parts, body) = upstream.into_parts();
    let content_range = parts
        .headers
        .get(header::CONTENT_RANGE)
        .filter(|_| parts.status == StatusCode::PARTIAL_CONTENT)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("bytes "))
        .and_then(|value| value.split('/').next())
        .map(str::to_owned);
    let body = if *method == Method::HEAD {
        Body::empty()
    } else {
        body
    };
    let mut response = Response::new(body);
    *response.status_mut() = parts.status;
    let headers = response.headers_mut();
    for name in [header::CONTENT_LENGTH, header::CONTENT_RANGE] {
        if let Some(value) = parts.headers.get(&name) {
            headers.insert(name, value.clone());
        }
    }
    if parts
        .headers
        .get(header::ACCEPT_RANGES)
        .is_some_and(|value| value.as_bytes() == b"bytes")
    {
        headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    }
    if let Some(etag) = parts
        .headers
        .get(header::ETAG)
        .filter(|value| !value.as_bytes().starts_with(b"W/"))
    {
        headers.insert(header::ETAG, etag.clone());
    }
    (response, content_range)
}

/// `HEAD` 问插件资源：不读，大小是插件声明的。
fn unread(size: u64) -> Response {
    let mut response = Response::new(Body::empty());
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, HeaderValue::from(size));
    response
}

/// `resources/read` 读到的内容：不支持 `Range`，从头下。
fn in_memory(bytes: Vec<u8>, method: &Method) -> (Response, Option<String>) {
    let length = bytes.len();
    let body = if *method == Method::HEAD {
        Body::empty()
    } else {
        Body::from(bytes)
    };
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    (response, None)
}
