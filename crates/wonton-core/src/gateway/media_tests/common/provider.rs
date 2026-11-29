//! 假提供方：按契约记偏移、回 206 的本机 HTTP 服务。

use super::*;

/// 假提供方的状态：一个上传号对应的已收字节；`forget` 打开后 `HEAD`、`PATCH` 一律回 404（上传过期）。
#[derive(Default)]
pub(in crate::gateway) struct Uploads {
    next: u32,
    received: Vec<(String, Vec<u8>)>,
    pub(in crate::gateway) forget: bool,
    pub(in crate::gateway) started: Vec<Value>,
}

pub(in crate::gateway) type Shared = Arc<Mutex<Uploads>>;

pub(in crate::gateway) const CONTENT: &[u8] = b"0123456789";

pub(in crate::gateway) fn range_start(
    headers: &HeaderMap,
    name: header::HeaderName,
) -> Option<usize> {
    let value = headers.get(name)?.to_str().ok()?;
    let spec = value.strip_prefix("bytes")?.trim_start_matches(['=', ' ']);
    spec.split('-').next()?.parse().ok()
}

pub(in crate::gateway) fn partial(start: usize) -> Response {
    let body = CONTENT[start..].to_vec();
    (
        StatusCode::PARTIAL_CONTENT,
        [
            (
                header::CONTENT_RANGE,
                format!("bytes {start}-{}/{}", CONTENT.len() - 1, CONTENT.len()),
            ),
            (header::ETAG, "\"v1\"".to_owned()),
        ],
        body,
    )
        .into_response()
}

pub(in crate::gateway) fn provider(shared: Shared) -> Router {
    let (start, head, patch, finish) = (shared.clone(), shared.clone(), shared.clone(), shared);
    caps(
        &["upload", "download", "playback", "list", "catalog"],
        &["photo", "video"],
    )
    .route(
        "/uploads",
        post(move |body: Bytes| async move {
            let mut state = start.lock().unwrap();
            let started: Value = serde_json::from_slice(&body).unwrap();
            if started["path"] == "deny" {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            state.started.push(started);
            state.next += 1;
            let id = format!("u{}", state.next);
            state.received.push((id.clone(), Vec::new()));
            axum::Json(json!({"upload_id": id, "upload_offset": 0})).into_response()
        }),
    )
    .route(
        "/uploads/{id}",
        axum::routing::head(move |Path(id): Path<String>| async move {
            let state = head.lock().unwrap();
            match state.received.iter().find(|(known, _)| *known == id) {
                Some((_, bytes)) if !state.forget => (
                    StatusCode::OK,
                    [(UPLOAD_OFFSET_HEADER, bytes.len().to_string())],
                )
                    .into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        })
        .patch(
            move |Path(id): Path<String>, headers: HeaderMap, body: Bytes| async move {
                let mut state = patch.lock().unwrap();
                if state.forget {
                    return StatusCode::NOT_FOUND.into_response();
                }
                let (_, bytes) = state
                    .received
                    .iter_mut()
                    .find(|(known, _)| *known == id)
                    .unwrap();
                // 只认 `Upload-Offset`，和真提供方一样（tus 的写法）。
                let at: usize = headers[UPLOAD_OFFSET_HEADER]
                    .to_str()
                    .unwrap()
                    .parse()
                    .unwrap();
                if at != bytes.len() {
                    let current = bytes.len();
                    return (
                        StatusCode::CONFLICT,
                        axum::Json(json!({"upload_offset": current})),
                    )
                        .into_response();
                }
                bytes.extend_from_slice(&body);
                axum::Json(json!({"upload_offset": bytes.len()})).into_response()
            },
        ),
    )
    .route(
        "/uploads/{id}/finish",
        post(move |Path(id): Path<String>| async move {
            let state = finish.lock().unwrap();
            let index = state
                .received
                .iter()
                .position(|(known, _)| *known == id)
                .unwrap();
            let duplicate = state.started[index]["path"] == "dup";
            axum::Json(json!({"item_id": format!("asset-{id}"), "duplicate": duplicate}))
        }),
    )
    .merge(reading())
}

/// 下载、播放、条目和封面这些读的路由。
pub(in crate::gateway) fn reading() -> Router {
    Router::new()
        .route(
            "/items/{id}/download",
            get(|headers: HeaderMap| async move {
                if headers
                    .get(header::IF_NONE_MATCH)
                    .is_some_and(|tag| tag == "\"v1\"")
                {
                    return StatusCode::NOT_MODIFIED.into_response();
                }
                match range_start(&headers, header::RANGE) {
                    Some(start) if start >= CONTENT.len() => (
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        [(header::CONTENT_RANGE, format!("bytes */{}", CONTENT.len()))],
                    )
                        .into_response(),
                    start => partial(start.unwrap_or(0)),
                }
            }),
        )
        .route(
            "/playback",
            post(|body: Bytes| async move {
                let request: Value = serde_json::from_slice(&body).unwrap();
                // `hls` 给转码流的相对地址（像 Jellyfin 适配器那样带令牌）；其余给带主机名的直连地址，
                // 主机名核心不认。
                let stream = if request["item"]["id"] == "hls" {
                    json!({"transcoded": "/hls/up-1/master.m3u8?token=abc"})
                } else {
                    json!({"direct": "http://upstream.invalid/stream/v1?token=abc"})
                };
                axum::Json(json!({
                    "session": "up-1",
                    "stream": stream,
                    "origin_stream": null,
                    "segments": [], "audio": [], "subtitles": [],
                    "seekable": true, "duration_ms": 10_000, "expires_at": 0,
                }))
            }),
        )
        .route("/hls/{*rest}", get(hls))
        .route(
            "/catalog/entries/{id}",
            get(|| async { axum::Json(json!({"entry": {"id": "s/1"}})) }),
        )
        .route(
            "/catalog/actions",
            post(|body: Bytes| async move {
                let action: Value = serde_json::from_slice(&body).unwrap();
                axum::Json(json!({"done": action["ids"], "failed": []}))
            }),
        )
        .route(
            "/items",
            get(|| async {
                let item = |id: &str, artwork: Value| {
                    json!({"id": id, "kind": "video", "title": id, "artist": null, "album": null,
                           "artwork_url": artwork, "duration_ms": null, "series": null,
                           "index": null, "played": false, "starred": false,
                           "source": "app.example.other"})
                };
                axum::Json(json!({"items": [
                    item("m1", json!("/items/m1/artwork")),
                    item("m2", Value::Null),
                ]}))
            }),
        )
        .route(
            "/items/{id}/artwork",
            get(|| async { ([(header::CONTENT_TYPE, "image/jpeg")], "jpeg") }),
        )
        .route(
            "/stream/v1",
            get(|headers: HeaderMap| async move {
                partial(range_start(&headers, header::RANGE).unwrap_or(0))
            }),
        )
        .route(
            "/playback/{session}/queue",
            put(|| async { StatusCode::NO_CONTENT }),
        )
}

/// 转码流：主列表、子列表里写相对地址，和 Jellyfin 的一样。
pub(in crate::gateway) async fn hls(Path(rest): Path<String>) -> &'static str {
    if rest.ends_with("master.m3u8") {
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1000000\nmain.m3u8?DeviceId=d1\n"
    } else if rest.ends_with("main.m3u8") {
        "#EXTM3U\n#EXTINF:6.0,\nhls1/main/0.ts?seg=0\n#EXT-X-ENDLIST\n"
    } else {
        "segment"
    }
}
