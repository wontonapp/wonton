//! 下载字节：范围、304、416 这类 HTTP 回答原样带过。

use super::*;

#[tokio::test]
async fn download_bytes_keep_the_range_and_the_http_answers() {
    let f = fixture().await;
    let (status, task) = f
        .json(
            Method::POST,
            "/_wonton/api/media/tasks",
            json!({
                "kind": "download", "person": "", "device": "",
                "target": {"kind": "download", "value": {
                    "id": "v1", "kind": "video", "title": "海边", "artist": null, "album": null,
                    "artwork_url": null, "duration_ms": null, "series": null, "index": null,
                    "played": false, "starred": false,
                }},
                "options": {"wifi_only": false, "charging_only": false, "max_bitrate": null,
                            "albums": [], "force_now": false},
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{task}");
    let path = task_item_content_path(task["id"].as_str().unwrap().parse().unwrap(), "v1");
    let (status, headers, body) = f
        .send(
            Method::GET,
            &path,
            &[("range", "bytes=3-".into())],
            Body::empty(),
        )
        .await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(headers[header::CONTENT_RANGE], "bytes 3-9/10");
    assert_eq!(body, b"3456789");
    // 缓存命中的 304、越界的 416 是 HTTP 的回答，原样回来，不是失败信封。
    let etag = headers[header::ETAG].to_str().unwrap().to_owned();
    let (status, _, body) = f
        .send(
            Method::GET,
            &path,
            &[("if-none-match", etag)],
            Body::empty(),
        )
        .await;
    assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0));
    let (status, headers, _) = f
        .send(
            Method::GET,
            &path,
            &[("range", "bytes=20-".into())],
            Body::empty(),
        )
        .await;
    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(headers[header::CONTENT_RANGE], "bytes */10");
}
