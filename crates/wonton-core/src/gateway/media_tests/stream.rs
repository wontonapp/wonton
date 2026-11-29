//! 会话流和队列条目的流地址经核心连到提供方路径。

use super::*;

#[tokio::test]
async fn the_session_stream_goes_through_the_core_to_the_provider_path() {
    let f = fixture().await;
    let (id, session) = f.start_session().await;
    let stream: ProviderStream = serde_json::from_value(session["plan"]["stream"].clone()).unwrap();
    // 客户端拿到核心的地址，接上提供方流的文件名；提供方的主机和查询串（令牌）都不下发。
    let path = format!("{}/v1", session_stream_path(id));
    assert_eq!(stream, ProviderStream::Direct(path.clone()));
    assert!(session["plan"]["origin_stream"].is_null());
    let (status, _, body) = f
        .send(
            Method::GET,
            &path,
            &[("range", "bytes=8-".into())],
            Body::empty(),
        )
        .await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"89");
    assert_eq!(f.hits("GET /stream/v1?token=abc"), 1);
}

#[tokio::test]
async fn a_queued_item_streams_from_its_own_plan_and_anything_else_is_gone() {
    let f = fixture().await;
    let (id, _) = f.start_session().await;
    let next = json!({
        "id": "v2", "kind": "video", "title": "下一集", "artist": null, "album": null,
        "artwork_url": null, "duration_ms": 10000, "series": null, "index": null,
        "played": false, "starred": false,
    });
    let enqueue =
        json!({"revision": 0, "op": {"op": "enqueue", "value": {"at": null, "item": next}}});
    let (status, _) = f
        .json(Method::POST, "/_wonton/api/media/queue", enqueue)
        .await;
    assert_eq!(status, StatusCode::OK);
    let plans = f.hits("POST /playback");
    for _ in 0..2 {
        let path = session_item_stream_path(id, "v2");
        let (status, _, body) = f
            .send(
                Method::GET,
                &path,
                &[("range", "bytes=8-".into())],
                Body::empty(),
            )
            .await;
        assert_eq!(
            (status, body.as_slice()),
            (StatusCode::PARTIAL_CONTENT, &b"89"[..])
        );
    }
    // 播放器一段段取，计划只要一次。
    assert_eq!(f.hits("POST /playback"), plans + 1);
    let (_, _, body) = f
        .send(
            Method::GET,
            &session_item_stream_path(id, "v9"),
            &[],
            Body::empty(),
        )
        .await;
    let failure: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(failure["code"], "media_gone");
}
