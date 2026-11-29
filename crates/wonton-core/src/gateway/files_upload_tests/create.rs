//! 建上传：先给编号，不能建时说明原因。

use super::*;

#[tokio::test]
async fn creating_an_upload_issues_an_id_that_is_not_a_file_yet() {
    let (home, _, tusd) = home().await;
    let id = home.pending(tusd, 10, b"").await;
    let reply = home.get(&info(&id)).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.error_kind(), "file_unknown");
}

#[tokio::test]
async fn creating_an_upload_says_why_it_cannot() {
    let (home, _, tusd) = home().await;
    for (upload, device, status, kind) in [
        (
            create_upload(u64::MAX / 2),
            Some("phone"),
            507,
            "storage_full",
        ),
        (create_upload(u64::MAX), Some("phone"), 507, "storage_full"),
        (
            json!({"SizeIsDeferred": true, "MetaData": {"filename": "a.txt"}}),
            Some("phone"),
            400,
            "invalid_input",
        ),
        (
            json!({"Size": 10, "MetaData": {}}),
            Some("phone"),
            400,
            "invalid_input",
        ),
        // 请求没有经过网关：tusd 只在私有网络里，这是最后一道。
        (create_upload(10), None, 401, "unauthenticated"),
    ] {
        let reply = home
            .hook(tusd, hook_body("pre-create", &upload, device))
            .await;
        assert_eq!(reply.status, StatusCode::OK, "钩子本身是通的");
        let answer = reply.json();
        assert_eq!(answer["RejectUpload"], true, "{upload}");
        let response = &answer["HTTPResponse"];
        assert_eq!(response["StatusCode"], status, "{upload}");
        assert_eq!(response["Header"]["X-Wonton-Error"], kind);
        let body: Value = serde_json::from_str(response["Body"].as_str().unwrap()).unwrap();
        assert_eq!(body["error"]["kind"], kind);
    }
}
