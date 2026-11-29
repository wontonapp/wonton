//! 设备身份：只有配对设备本身能进。

use super::*;

#[tokio::test]
async fn only_the_paired_device_itself_gets_in() {
    let f = fixture().await;
    let response = tower::ServiceExt::oneshot(
        f.app.clone(),
        Request::builder()
            .uri("/_wonton/api/media/tasks")
            .header(header::HOST, format!("{CORE}:18480"))
            .extension(f.peer)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let (status, failure) = f
        .json(
            Method::POST,
            "/_wonton/api/media/tasks",
            json!({
                "kind": "upload", "person": "@someone-else:example.com", "device": "",
                "target": {"kind": "upload", "value": []},
                "options": {"wifi_only": false, "charging_only": false, "max_bitrate": null,
                            "albums": [], "force_now": false},
            }),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(failure["code"], "permission_denied");
}
