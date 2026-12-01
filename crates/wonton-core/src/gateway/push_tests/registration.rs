//! 推送登记：只有配对过、经隧道来的设备能登记，吊销设备时登记一并作废。

use super::common::*;
use super::*;

#[tokio::test]
async fn only_paired_devices_through_the_tunnel_can_register_for_push() {
    let home = Home::start().await;

    let (status, _, body) = home.register(Some(home.phone)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["gateway_url"],
        "http://push.wonton.internal/_matrix/push/v1/notify"
    );
    let pushkey = body["pushkey"].as_str().unwrap().to_owned();
    assert_eq!(pushkey.len(), 64, "256 位随机数");
    let (_, _, again) = home.register(Some(home.phone)).await;
    assert_eq!(
        again["pushkey"],
        pushkey.as_str(),
        "再登记一次，pushkey 不变"
    );

    // 局域网（没有隧道身份）和没登记的设备都不行。
    let (status, headers, _) = home.register(None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(error_kind(&headers), Some("unauthenticated"));
    let stranger = SecretKey::generate().public();
    let (status, _, _) = home.register(Some(stranger)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, headers, body) = home
        .send(
            Method::PUT,
            CORE,
            "/_wonton/push/registration",
            Some(home.phone),
            "127.0.0.1:50000",
            json!({"endpoint": "ftp://ntfy.example/up", "keys": {"p256dh": P256DH, "auth": AUTH}}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(error_kind(&headers), Some("invalid_input"));

    let unregister = |peer| {
        home.send(
            Method::DELETE,
            CORE,
            "/_wonton/push/registration",
            peer,
            "127.0.0.1:50000",
            Value::Null,
        )
    };
    let (status, _, body) = unregister(Some(home.phone)).await;
    assert_eq!((status, body), (StatusCode::OK, json!({"removed": true})));
    let (_, _, body) = unregister(Some(home.phone)).await;
    assert_eq!(body, json!({"removed": false}));
}

#[tokio::test]
async fn revoking_a_device_drops_its_push_registration() {
    let home = Home::start().await;
    let (_, _, body) = home.register(Some(home.phone)).await;
    let pushkey = body["pushkey"].as_str().unwrap().to_owned();
    assert!(home.push.registration(&home.phone).is_some());

    let (status, _, body) = home
        .send(
            Method::DELETE,
            CORE,
            &format!("/_wonton/api/devices/{}", home.phone),
            None,
            "127.0.0.1:50000",
            Value::Null,
        )
        .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "管理 API 要主人令牌：{body}"
    );
    let mut request = hyper::Request::builder()
        .method(Method::DELETE)
        .uri(format!("/_wonton/api/devices/{}", home.phone))
        .header(header::HOST, CORE)
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    request.extensions_mut().insert(ConnectInfo(
        "127.0.0.1:50000".parse::<SocketAddr>().unwrap(),
    ));
    let response = home.app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    assert!(!home.tunnel.devices.contains(&home.phone));
    assert!(
        home.push.registration(&home.phone).is_none(),
        "吊销设备时删掉推送登记"
    );
    let (_, body) = home.notify(TUWUNEL, None, &pushkey).await;
    assert_eq!(body, json!({"rejected": [pushkey]}));
}
