//! 请求体的体积和 JSON 门槛。

use super::*;

#[tokio::test]
async fn an_oversized_or_non_json_body_is_not_forwarded() {
    let home = Home::start(SendLimits::default()).await;
    let (status, _, body) = home
        .device(
            Method::POST,
            "/_matrix/client/v3/createRoom",
            json!({"name": "x".repeat(300 * 1024)}),
        )
        .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    assert_eq!(body["errcode"], "M_TOO_LARGE");
    let (status, _, body) = home
        .send(
            Method::POST,
            MATRIX_HOST,
            "/_matrix/client/v3/createRoom",
            Some(home.phone),
            "127.0.0.1:50000",
            Some(DEVICE_TOKEN),
            "不是 JSON".into(),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["errcode"], "M_BAD_JSON");
}
