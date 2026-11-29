//! 范围请求、ETag、续传和媒体类型的下发头。

use super::*;

#[tokio::test]
async fn downloads_support_ranges_and_strong_etags() {
    let home = home().await;
    let bytes: Vec<u8> = (0..=255u8).cycle().take(200_000).collect();
    let id = home.f.shared_with_owner("videos/a.mp4", &bytes);
    let path = content(&id);

    let whole = home.get(&path).await;
    assert_eq!(whole.status, StatusCode::OK);
    assert_eq!(whole.body, bytes);
    assert_eq!(whole.header(header::CONTENT_LENGTH), "200000");
    assert_eq!(whole.header(header::ACCEPT_RANGES), "bytes");
    assert_eq!(whole.header(header::CONTENT_TYPE), "video/mp4");
    let etag = whole.header(header::ETAG).to_owned();
    assert!(
        etag.starts_with('"') && etag.ends_with('"'),
        "强 ETag：{etag}"
    );

    let head = home.call(Method::HEAD, &path).await;
    assert_eq!(head.status, StatusCode::OK);
    assert!(head.body.is_empty());
    assert_eq!(head.header(header::CONTENT_LENGTH), "200000");
    assert_eq!(head.header(header::ETAG), etag);

    let part = home.range(&path, "bytes=70000-70009", None).await;
    assert_eq!(part.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.body, bytes[70000..70010]);
    assert_eq!(
        part.header(header::CONTENT_RANGE),
        "bytes 70000-70009/200000"
    );
    assert_eq!(part.header(header::CONTENT_LENGTH), "10");

    let tail = home.range(&path, "bytes=199990-", Some(&etag)).await;
    assert_eq!(tail.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(tail.body, bytes[199_990..]);

    let past = home.range(&path, "bytes=200000-", None).await;
    assert_eq!(past.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(past.header(header::CONTENT_RANGE), "bytes */200000");
}

/// 续传中文件变了：`ETag` 和 `If-Range` 对不上，从头下（ADR-0020 的“生命周期”）。
#[tokio::test]
async fn a_file_changed_during_a_resume_restarts_from_the_beginning() {
    let home = home().await;
    let id = home.f.shared_with_owner("docs/a.bin", b"first version");
    let etag = home
        .get(&content(&id))
        .await
        .header(header::ETAG)
        .to_owned();
    home.f.put("docs/a.bin", b"second version!");
    let reply = home.range(&content(&id), "bytes=5-", Some(&etag)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.body, b"second version!");
    assert_ne!(reply.header(header::ETAG), etag);
}

#[tokio::test]
async fn only_media_is_served_with_its_type_the_rest_is_a_sandboxed_attachment() {
    let home = home().await;
    for (path, expected_type, inline) in [
        ("media/a.jpg", "image/jpeg", true),
        ("media/a.mp3", "audio/mpeg", true),
        ("media/a.html", "application/octet-stream", false),
        ("media/a.svg", "application/octet-stream", false),
        ("media/a.pdf", "application/octet-stream", false),
    ] {
        let id = home.f.shared_with_owner(path, b"<script>alert(1)</script>");
        let reply = home.get(&content(&id)).await;
        assert_eq!(reply.header(header::CONTENT_TYPE), expected_type, "{path}");
        assert_eq!(reply.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
        assert_eq!(reply.header(header::CONTENT_SECURITY_POLICY), "sandbox");
        let disposition = reply.header(header::CONTENT_DISPOSITION);
        assert_eq!(disposition.is_empty(), inline, "{path}: {disposition}");
        if !inline {
            assert!(disposition.starts_with("attachment; filename*=UTF-8''"));
        }
    }
    // 上传时声明的类型不算数。
    let id = home.f.save(
        "evil.html",
        Origin::Share {
            reference: crate::files::share_fs::ShareRef::parse("wonton-share:media/a.html")
                .unwrap(),
        },
        [Accessor::Owner].into(),
    );
    let reply = home.get(&content(&id)).await;
    assert_eq!(
        reply.header(header::CONTENT_TYPE),
        "application/octet-stream"
    );
}

/// 416 没有传字节：不算下载成功，也不说内容是什么。
#[tokio::test]
async fn a_range_past_the_end_is_not_a_download() {
    let home = home().await;
    let service = plugin_service().await;
    home.f.host.services.lock().unwrap().insert(
        "app.immich".into(),
        [("server".to_owned(), service.to_string())].into(),
    );
    let local = home.f.uploaded("a.jpg", b"0123");
    let remote = home
        .f
        .save("b.jpg", plugin_origin("/file"), [Accessor::Owner].into());
    for id in [&local, &remote] {
        let reply = home.range(&content(id), "bytes=9-", None).await;
        assert_eq!(reply.status, StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(reply.header(header::CONTENT_TYPE), "");
        assert_eq!(reply.header(header::CONTENT_DISPOSITION), "");
        assert_eq!(reply.header(header::CONTENT_SECURITY_POLICY), "sandbox");
    }
    let lines = home.f.audit_lines();
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert_eq!(line["event"], "file_download");
        assert_eq!(line["outcome"], "range_not_satisfiable");
        assert!(line["range"].is_null());
    }
}
