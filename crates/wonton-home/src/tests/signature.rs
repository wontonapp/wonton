//! 签名校验：原始请求体、时间窗和持久化的 nonce。

use super::*;

#[tokio::test]
async fn signature_checks_raw_body_timestamp_and_durable_nonce() {
    let fixture = Fixture::new().await;
    let invite = fixture.invite().await;
    let body = format!("{{ \"invite\" : \"{invite}\" }}");
    let nonce = "00000000000000000000000000000001";
    assert_eq!(
        fixture
            .signed(&key(1), "POST", "/homes", &body, nonce, now())
            .send()
            .await
            .unwrap()
            .status(),
        201
    );
    assert_eq!(
        fixture
            .signed(&key(1), "POST", "/homes", &body, nonce, now())
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let altered = fixture
        .signed(
            &key(2),
            "POST",
            "/homes",
            &body,
            "00000000000000000000000000000002",
            now(),
        )
        .body(body.replace(' ', ""));
    assert_eq!(altered.send().await.unwrap().status(), 401);
    assert_eq!(
        fixture
            .signed(
                &key(2),
                "POST",
                "/homes",
                &body,
                "00000000000000000000000000000003",
                now() - 301
            )
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let persisted: Value =
        serde_json::from_slice(&std::fs::read(&fixture.app.config.state).unwrap()).unwrap();
    assert_eq!(persisted["nonces"].as_object().unwrap().len(), 1);
}
