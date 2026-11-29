//! 上传只给配对设备，也只属于创建它的那台设备。

use super::*;

#[tokio::test]
async fn uploads_are_for_paired_devices_speaking_tus() {
    let (home, fake, tusd) = home().await;
    let id = home.pending(tusd, 10, b"").await;
    let path = format!("/_wonton/files/uploads/{id}");
    let base = "/_wonton/files/uploads/";

    let no_files_header = hyper::Request::builder()
        .method(Method::POST)
        .uri(base)
        .header(hyper::header::HOST, format!("{}:18480", super::tests::CORE))
        .header("tus-resumable", "1.0.0")
        .extension(home.device)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        home.send(no_files_header).await.error_kind(),
        "unauthenticated"
    );

    let no_peer = hyper::Request::builder()
        .method(Method::HEAD)
        .uri(&path)
        .header(hyper::header::HOST, format!("{}:18480", super::tests::CORE))
        .header("tus-resumable", "1.0.0")
        .header("x-wonton-files", "1")
        .body(Body::empty())
        .unwrap();
    assert_eq!(home.send(no_peer).await.error_kind(), "unauthenticated");

    for (method, path) in [(Method::POST, base), (Method::PATCH, path.as_str())] {
        let reply = home.call(method, path).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "没带 Tus-Resumable");
        assert_eq!(reply.error_kind(), "invalid_input");
    }

    // 不是核心发的编号，到不了 tusd。
    let reply = home
        .send(home.tus(Method::HEAD, &FileId::from_bytes([1; 16])))
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(fake.calls(), None, "这些请求都没有转发");
}

#[tokio::test]
async fn an_upload_belongs_to_the_device_that_created_it() {
    let (home, fake, tusd) = home().await;
    let id = home.pending_of("phone", tusd, 5, b"he").await;
    for method in [Method::HEAD, Method::PATCH, Method::DELETE] {
        let reply = home.send(home.tus(method.clone(), &id)).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{method}");
        assert_eq!(reply.error_kind(), "not_shared");
    }
    assert_eq!(fake.calls(), None, "到不了 tusd");
    let pending = home.f.dir.path().join(format!("files/pending/{id}.json"));
    assert!(pending.exists());
}
