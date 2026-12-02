//! 核心钩子的拒绝原样回到手机；取消后数据删掉、编号不再认。

use super::*;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用它起一次性的 tusd"]
async fn tusd_passes_the_cores_refusals_through_and_cancels() {
    let s = setup().await;
    // 放不下：核心的钩子说的状态码、错误体和响应头原样到手机。
    let request = s
        .tus(Method::POST, "/_wonton/files/uploads/")
        .header("upload-length", (u64::MAX / 2).to_string())
        .header("upload-metadata", "filename YS5iaW4=")
        .body(Body::empty())
        .unwrap();
    let full = s.send(request).await;
    assert_eq!(
        full.status,
        StatusCode::INSUFFICIENT_STORAGE,
        "{}",
        s.tusd.logs().unwrap_or_default()
    );
    assert_eq!(full.header("x-wonton-error"), "storage_full");
    let body: serde_json::Value = serde_json::from_slice(&full.body).unwrap();
    assert_eq!(body["error"]["kind"], "storage_full");

    let request = s
        .tus(Method::POST, "/_wonton/files/uploads/")
        .header("upload-defer-length", "1")
        .header("upload-metadata", "filename YS5iaW4=")
        .body(Body::empty())
        .unwrap();
    let deferred = s.send(request).await;
    assert_eq!(deferred.status, StatusCode::BAD_REQUEST);
    assert_eq!(deferred.header("x-wonton-error"), "invalid_input");

    // 空文件没有 PATCH，创建完就是文件。
    let empty = s.create(0).await;
    let info = s
        .call(Method::GET, &format!("/_wonton/files/{empty}"))
        .await;
    assert_eq!(
        info.status,
        StatusCode::OK,
        "{}",
        s.tusd.logs().unwrap_or_default()
    );

    // 取消：数据删掉，编号不再认。
    let id = s.create(10).await;
    let path = format!("/_wonton/files/uploads/{id}");
    let stored = s.home.f.uploads_dir().join(id.as_str());
    assert!(stored.exists());
    assert_eq!(
        s.call(Method::DELETE, &path).await.status,
        StatusCode::NO_CONTENT
    );
    assert!(!stored.exists());
    let gone = s.call(Method::HEAD, &path).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(gone.header("x-wonton-error"), "file_unknown");
}
