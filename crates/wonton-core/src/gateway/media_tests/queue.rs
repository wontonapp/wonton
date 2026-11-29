//! 队列改动的修订号：旧改动回 409 和当前队列。

use super::*;

#[tokio::test]
async fn a_queue_change_from_an_old_revision_gets_409_and_the_current_queue() {
    let f = fixture().await;
    let item = json!({
        "id": "t1", "kind": "video", "title": "夜曲", "artist": null, "album": null,
        "artwork_url": null, "duration_ms": null, "series": null, "index": null,
        "played": false, "starred": false,
    });
    let enqueue =
        json!({"revision": 0, "op": {"op": "enqueue", "value": {"at": null, "item": item}}});
    let (status, first) = f
        .json(Method::POST, "/_wonton/api/media/queue", enqueue.clone())
        .await;
    assert_eq!(
        (status, first["revision"].as_u64()),
        (StatusCode::OK, Some(1))
    );
    let (status, current) = f
        .json(Method::POST, "/_wonton/api/media/queue", enqueue)
        .await;
    assert_eq!((status, current), (StatusCode::CONFLICT, first.clone()));
    let (_, read) = f
        .json(Method::GET, "/_wonton/api/media/queue", Value::Null)
        .await;
    assert_eq!(read, first);
}
