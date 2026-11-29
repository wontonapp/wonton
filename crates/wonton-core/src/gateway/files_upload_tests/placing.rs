//! 放文件：等最后一块到齐、失败重试、数据对不上、记录写不成、重复放、客户端不在也照放。

use super::*;

#[tokio::test]
async fn the_last_patch_answers_only_when_the_file_is_available() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;

    fake.offset.store(3, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        home.get(&info(&id)).await.error_kind(),
        "file_unknown",
        "还没传完"
    );

    fake.offset.store(5, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    let file = home.get(&info(&id)).await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.json()["name"], "a.txt");
    assert_eq!(file.json()["size"], 5);
    assert_eq!(file.json()["source"]["type"], "device");
    assert_eq!(
        std::fs::read(home.f.home_dir().join("transfers/a.txt")).unwrap(),
        b"hello"
    );
    assert!(!home.f.uploads_dir().join(id.as_str()).exists());

    let line = home.f.audit_lines().pop().unwrap();
    assert_eq!(line["event"], "file_upload");
    assert_eq!(line["file"], id.as_str());
    assert_eq!(line["device"], home.device.0.to_string());
    assert_eq!(line["outcome"], "ok");

    // tusd 那边已经没有它了，进度由核心回答。
    fake.seen.lock().unwrap().take();
    let head = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(head.header("upload-offset"), "5");
    assert_eq!(head.header("upload-length"), "5");
    assert_eq!(head.header("tus-resumable"), "1.0.0");
    assert_eq!(head.header("cache-control"), "no-store");
    assert_eq!(fake.calls(), None);
    let again = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(again.error_kind(), "invalid_input");
    assert_eq!(fake.calls(), None);
}

#[tokio::test]
async fn a_failed_placement_is_reported_and_retried() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;
    let transfers = home.f.home_dir().join("transfers");
    let aside = home.f.dir.path().join("transfers-aside");
    std::fs::rename(&transfers, &aside).unwrap();
    std::os::unix::fs::symlink(home.f.dir.path(), &transfers).unwrap();

    fake.offset.store(5, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_kind(), "permission_denied");
    let line = home.f.audit_lines().pop().unwrap();
    assert_eq!(line["outcome"], "permission_denied");

    std::fs::remove_file(&transfers).unwrap();
    std::fs::rename(&aside, &transfers).unwrap();
    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::OK);
}

#[tokio::test]
async fn post_finish_places_the_file_even_if_the_client_is_gone() {
    let (home, _, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;
    let upload = json!({"ID": id, "Size": 5, "MetaData": {"filename": "a.txt"}});
    let reply = home
        .hook(tusd, hook_body("post-finish", &upload, Some("phone")))
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    for _ in 0..500 {
        if home.get(&info(&id)).await.status == StatusCode::OK {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("等了 5 秒文件还没放好");
}

#[tokio::test]
async fn data_that_does_not_match_the_declared_length_is_not_a_file() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello, more than declared").await;
    fake.offset.store(5, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(reply.error_kind(), "internal");
    assert!(!home.f.home_dir().join("transfers/a.txt").exists());
}

/// 记录写不成（磁盘满时就是这样）：文件已经在 `transfers` 里，数据也还在。之后重试收敛到同一个文件，客户端看到的是原因，不是 tusd 的裸错误。
#[tokio::test]
async fn a_record_that_cannot_be_written_converges_on_retry() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;
    let records = home.f.dir.path().join("files/records");
    let saved = home.f.dir.path().join("records-aside");
    std::fs::rename(&records, &saved).unwrap();
    std::fs::write(&records, "").unwrap();

    fake.offset.store(5, Ordering::SeqCst);
    let reply = home.send(home.tus(Method::PATCH, &id)).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(reply.error_kind(), "internal");
    let transfers = home.f.home_dir().join("transfers");
    assert!(transfers.join("a.txt").exists());
    assert!(home.f.uploads_dir().join(id.as_str()).exists());

    std::fs::remove_file(&records).unwrap();
    std::fs::rename(&saved, &records).unwrap();
    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::OK);
    let names: Vec<_> = std::fs::read_dir(&transfers)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|name| name != ".wonton-trash")
        .collect();
    assert_eq!(names, ["a.txt"], "不多出一份");
    assert!(!home.f.uploads_dir().join(id.as_str()).exists());
}

/// 记录写好了但没来得及清理：再放一次把数据清掉，不会每小时重放一次。
#[tokio::test]
async fn placing_what_already_has_a_record_clears_the_leftovers() {
    let (home, _, tusd) = home().await;
    let id = home.pending(tusd, 5, b"hello").await;
    home.f.files.finish_upload(&id, &any_langs()).await.unwrap();
    let data = home.f.uploads_dir().join(id.as_str());
    let pending = home.f.dir.path().join(format!("files/pending/{id}.json"));
    assert!(!pending.exists());
    std::fs::write(&data, "hello").unwrap();
    home.f.files.finish_upload(&id, &any_langs()).await.unwrap();
    assert!(!data.exists());
}

/// 放文件失败时也要回 tusd 的响应：客户端没有 `Location` 就没法问进度，可之后清理照样会把文件放好。
#[tokio::test]
async fn creating_a_complete_upload_answers_with_its_location_even_if_placing_fails() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 0, b"").await;
    *fake.location.lock().unwrap() = Some(format!("/files/{id}"));
    let transfers = home.f.home_dir().join("transfers");
    let aside = home.f.dir.path().join("transfers-aside");
    std::fs::rename(&transfers, &aside).unwrap();
    std::os::unix::fs::symlink(home.f.dir.path(), &transfers).unwrap();

    let request = home
        .request(Method::POST, "/_wonton/files/uploads/")
        .header("tus-resumable", "1.0.0")
        .header("upload-length", "0")
        .body(Body::empty())
        .unwrap();
    let reply = home.send(request).await;
    assert_eq!(reply.status, StatusCode::CREATED);
    assert_eq!(
        reply.header(hyper::header::LOCATION),
        format!("/files/{id}")
    );

    std::fs::remove_file(&transfers).unwrap();
    std::fs::rename(&aside, &transfers).unwrap();
    let reply = home.send(home.tus(Method::HEAD, &id)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::OK);
}
