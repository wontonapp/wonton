//! 上传：开一次、断点续传、完成、换号和上游拒绝。

use super::*;

#[tokio::test]
async fn upload_opens_once_resumes_from_the_offset_and_finishes() {
    let f = fixture().await;
    let task = f.upload_task("DCIM/1.jpg").await;
    let start = task_upload_path(task.parse().unwrap(), "i1");
    let (status, offset) = f.json(Method::POST, &start, Value::Null).await;
    assert_eq!(
        (status, offset["upload_offset"].as_u64()),
        (StatusCode::OK, Some(0))
    );
    assert_eq!(f.uploads.lock().unwrap().started[0]["path"], "DCIM/1.jpg");

    let (status, offset) = f.patch(&task, "bytes 0-4/10", b"01234").await;
    assert_eq!(
        (status, offset["upload_offset"].as_u64()),
        (StatusCode::OK, Some(5))
    );
    // 再开一次：核心按记下的号查断点，不重开。
    let (_, offset) = f.json(Method::POST, &start, Value::Null).await;
    assert_eq!(offset["upload_offset"].as_u64(), Some(5));
    assert_eq!(f.hits("POST /uploads"), 1);
    assert_eq!(f.hits("HEAD /uploads/u1"), 1);

    let (status, offset) = f.patch(&task, "bytes 0-4/10", b"01234").await;
    assert_eq!(
        (status, offset["upload_offset"].as_u64()),
        (StatusCode::CONFLICT, Some(5))
    );

    let (status, _) = f.patch(&task, "bytes 5-9/10", b"56789").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(f.hits("POST /uploads/u1/finish"), 1);
    let (_, read) = f
        .json(
            Method::GET,
            &format!("/_wonton/api/media/tasks/{task}"),
            Value::Null,
        )
        .await;
    assert_eq!(read["state"], "done");
    assert_eq!(read["progress"]["done"], 10);
}

#[tokio::test]
async fn a_duplicate_found_at_finish_is_skipped_not_failed() {
    let f = fixture().await;
    let task = f.upload_task("dup").await;
    let start = task_upload_path(task.parse().unwrap(), "i1");
    f.json(Method::POST, &start, Value::Null).await;
    let (status, _) = f.patch(&task, "bytes 0-9/10", CONTENT).await;
    assert_eq!(status, StatusCode::OK);
    let (_, read) = f
        .json(
            Method::GET,
            &format!("/_wonton/api/media/tasks/{task}"),
            Value::Null,
        )
        .await;
    assert_eq!(read["state"], "done");
    assert_eq!(read["target"]["value"][0]["state"]["state"], "skipped");
}

#[tokio::test]
async fn an_upload_the_provider_forgot_is_opened_again() {
    let f = fixture().await;
    let task = f.upload_task("DCIM/2.jpg").await;
    let start = task_upload_path(task.parse().unwrap(), "i1");
    f.json(Method::POST, &start, Value::Null).await;
    f.patch(&task, "bytes 0-4/10", b"01234").await;
    f.uploads.lock().unwrap().forget = true;
    let (_, offset) = f.json(Method::POST, &start, Value::Null).await;
    assert_eq!(offset["upload_offset"].as_u64(), Some(0));
    assert_eq!(f.hits("POST /uploads"), 2);
    // 新号接着用：续写落到 u2 上。
    f.uploads.lock().unwrap().forget = false;
    let (status, offset) = f.patch(&task, "bytes 0-4/10", b"01234").await;
    assert_eq!(
        (status, offset["upload_offset"].as_u64()),
        (StatusCode::OK, Some(5))
    );
    assert_eq!(f.hits("PATCH /uploads/u2"), 1);
}

#[tokio::test]
async fn upstream_401_fails_the_upload_task_without_backoff() {
    let f = fixture().await;
    let task = f.upload_task("deny").await;
    let start = task_upload_path(task.parse().unwrap(), "i1");
    let (_, failure) = f.json(Method::POST, &start, Value::Null).await;
    assert_eq!(failure["code"], "authentication_required");
    let (_, read) = f
        .json(
            Method::GET,
            &format!("/_wonton/api/media/tasks/{task}"),
            Value::Null,
        )
        .await;
    assert_eq!(read["state"]["failed"]["code"], "authentication_required");
    assert_eq!(read["retry_count"], 0);
}
