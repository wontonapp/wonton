//! 错误的类别、语言，以及注册后换入的符号链接。

use super::*;

#[tokio::test]
async fn errors_say_why() {
    let home = home().await;
    let unknown = FileId::from_bytes([7; 16]);
    let reply = home.get(&info(&unknown)).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.error_kind(), "file_unknown");
    assert_eq!(reply.json()["error"]["kind"], "file_unknown");

    let malformed = home.get("/_wonton/files/..%2f..%2fetc%2fpasswd").await;
    assert_eq!(malformed.error_kind(), "file_unknown");

    let bots_only = home.f.shared_with_bot("photos/b.jpg", "hermes");
    for path in [info(&bots_only), content(&bots_only)] {
        let reply = home.get(&path).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(reply.error_kind(), "not_shared");
    }
    assert!(home.f.shares_dir.join("photos/b.jpg").exists());
    let reply = home.call(Method::DELETE, &info(&bots_only)).await;
    assert_eq!(reply.error_kind(), "not_shared");

    let gone = home.f.shared_with_owner("photos/c.jpg", b"photo");
    std::fs::remove_file(home.f.shares_dir.join("photos/c.jpg")).unwrap();
    for path in [info(&gone), content(&gone)] {
        let reply = home.get(&path).await;
        assert_eq!(reply.status, StatusCode::GONE, "{path}");
        assert_eq!(reply.error_kind(), "file_gone");
    }
}

#[tokio::test]
async fn a_symlink_swapped_in_after_registration_is_refused() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/2025/a.jpg", b"photo");
    let dir = home.f.shares_dir.join("photos/2025");
    let outside = home.f.dir.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("a.jpg"), "secret").unwrap();
    std::fs::rename(&dir, home.f.dir.path().join("moved")).unwrap();
    std::os::unix::fs::symlink(&outside, &dir).unwrap();
    let reply = home.get(&content(&id)).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_kind(), "permission_denied");
    assert!(!reply.body.starts_with(b"secret"));
}

/// 文件接口的错误按 `Accept-Language` 挑语言：ja 和 fr-FR 拿到不同的同一句话（期望值由目录格式化出来）。
#[tokio::test]
async fn file_errors_follow_the_requested_language() {
    use crate::files::new_upload_id;

    let home = home().await;
    let path = info(&new_upload_id());
    let message = {
        let home = &home;
        move |header: &'static str| {
            let path = path.clone();
            async move {
                let reply = home
                    .send(
                        home.request(Method::GET, &path)
                            .header(header::ACCEPT_LANGUAGE, header)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await;
                assert_eq!(reply.error_kind(), "file_unknown", "{header}");
                reply.json()["error"]["message"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            }
        }
    };
    let ja = message("ja").await;
    let french = message("fr-FR").await;
    let expected = |tag: &str| {
        crate::l10n::CATALOG.format(
            crate::l10n::CATALOG.negotiate(&[tag]),
            "files-not-found",
            &[],
        )
    };
    assert_eq!(ja, expected("ja"));
    assert_eq!(french, expected("en"));
    assert_ne!(ja, french);
}
