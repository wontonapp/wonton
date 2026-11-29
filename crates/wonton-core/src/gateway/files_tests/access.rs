//! 设备身份、配对和 CORS 预检的门槛。

use super::*;

#[tokio::test]
async fn files_are_only_for_paired_devices_that_ask_explicitly() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/a.jpg", b"photo");
    let paths = [info(&id), content(&id), format!("{}/thumbnail", info(&id))];

    let host = format!("{CORE}:18480");
    let unknown = TunnelPeer(SecretKey::generate().public());
    for path in &paths {
        let bare = |builder: hyper::http::request::Builder| {
            builder
                .uri(path.as_str())
                .header(header::HOST, &host)
                .body(Body::empty())
                .unwrap()
        };
        // 局域网浏览器、插件网络：没有隧道身份，带了请求头也不行。
        let lan = bare(Request::builder().header("x-wonton-files", "1"));
        // 隧道身份随 WebView 的请求自动带上：`<img>`、导航不带自定义请求头。
        let webview = bare(Request::builder().extension(home.device));
        let wrong_value = bare(
            Request::builder()
                .extension(home.device)
                .header("x-wonton-files", "true"),
        );
        // 没配对的设备连不上隧道，这里防的是吊销和配对之间的缝。
        let not_paired = bare(
            Request::builder()
                .extension(unknown)
                .header("x-wonton-files", "1"),
        );
        for request in [lan, webview, wrong_value, not_paired] {
            let reply = home.send(request).await;
            assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{path}");
            assert_eq!(reply.error_kind(), "unauthenticated");
            assert_eq!(reply.json()["error"]["kind"], "unauthenticated");
            assert_eq!(reply.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
        }
    }
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::OK);
}

#[tokio::test]
async fn preflights_get_no_cors_headers() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/a.jpg", b"photo");
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri(content(&id))
        .header(header::HOST, format!("{CORE}:18480"))
        .header(header::ORIGIN, "http://app-evil.wonton.localhost:18480")
        .header("access-control-request-method", "GET")
        .header("access-control-request-headers", "x-wonton-files")
        .extension(home.device)
        .body(Body::empty())
        .unwrap();
    let reply = home.send(request).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert!(
        !reply
            .headers
            .keys()
            .any(|k| k.as_str().starts_with("access-control-")),
        "{:?}",
        reply.headers
    );
}

#[tokio::test]
async fn revoking_a_device_takes_effect_on_the_next_request() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/a.jpg", b"photo");
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::OK);
    home.tunnel.devices.remove(&home.device.0).unwrap();
    assert_eq!(home.get(&info(&id)).await.status, StatusCode::UNAUTHORIZED);
}
