//! 放好之后 tusd 已经没有数据：进度由核心回答；取消和放文件排同一个队。

use super::*;

/// tusd 刚删了数据、核心刚放好：客户端问进度时拿到 404，不能说要重传，否则多出一份 `a (1).txt`。
#[tokio::test]
async fn a_404_from_tusd_right_after_placing_reports_the_file_as_finished() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;
    let (files, task) = (home.f.files.clone(), id.clone());
    *fake.before_reply.lock().unwrap() = Some(Box::pin(async move {
        files.finish_upload(&task, &any_langs()).await.unwrap();
    }));
    fake.status.store(404, Ordering::SeqCst);

    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.header(hyper::header::HeaderName::from_static("upload-offset")),
        "5"
    );
    let transfers = home.f.home_dir().join("transfers");
    assert_eq!(std::fs::read(transfers.join("a.txt")).unwrap(), b"hello");
    assert!(!transfers.join("a (1).txt").exists());
}

/// 没放好就是数据真的没了：这次上传接不上了。
#[tokio::test]
async fn a_404_from_tusd_before_placing_means_upload_again() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"he").await;
    fake.status.store(404, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.error_kind(), "file_unknown");
    let again = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(again.error_kind(), "file_unknown");
}

/// 取消和放文件排同一个队：放文件时取消要等，取消之后放文件也不会再放。
#[tokio::test]
async fn cancelling_waits_for_placing_and_is_not_interleaved_with_it() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;
    let held = home.f.files.upload_turn(&id).await;
    let cancel = home.send(home.tus(Method::DELETE, &id));
    tokio::pin!(cancel);
    let waiting = tokio::time::timeout(std::time::Duration::from_millis(100), &mut cancel).await;
    assert!(waiting.is_err(), "别人在放的时候不能取消");
    assert_ne!(fake.calls(), Some(Method::DELETE), "tusd 的数据还不能删");
    drop(held);
    assert_eq!(cancel.await.status, StatusCode::NO_CONTENT);
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::NOT_FOUND);
    let placed = home.f.files.finish_upload(&id, &any_langs()).await;
    assert_eq!(
        placed.unwrap_err().kind,
        wonton_protocol::FileFailure::FileUnknown
    );
    assert!(!home.f.home_dir().join("transfers/a.txt").exists());
}
