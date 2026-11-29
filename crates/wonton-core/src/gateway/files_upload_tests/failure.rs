//! 传到一半出错：磁盘满认得出来，tusd 丢了上传就作废。

use super::*;

/// 传到一半 tusd 回 500：磁盘真满了才说 `storage_full`，别的 500 不猜。
#[tokio::test]
async fn a_full_disk_midway_is_told_apart_from_other_tusd_errors() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"he").await;
    fake.status.store(500, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(reply.error_kind(), "", "磁盘没满，tusd 的响应原样转");

    let pending = home.f.dir.path().join(format!("files/pending/{id}.json"));
    let text = std::fs::read_to_string(&pending).unwrap();
    let huge = text.replace("\"size\": 5", &format!("\"size\": {}", u64::MAX / 2));
    assert_ne!(text, huge);
    std::fs::write(&pending, huge).unwrap();
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(reply.error_kind(), "storage_full");
}

/// tusd 没有这个上传了（比如数据被删了）：不转它的裸 404，也不留着记录。
#[tokio::test]
async fn a_pending_upload_tusd_lost_is_forgotten() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"he").await;
    fake.status.store(404, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.error_kind(), "file_unknown");
    let pending = home.f.dir.path().join(format!("files/pending/{id}.json"));
    assert!(!pending.exists());
}
