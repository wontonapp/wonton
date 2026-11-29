//! tusd 不可达、在核心网络外时的回答。

use super::*;

#[tokio::test]
async fn an_unreachable_or_missing_tusd_is_reported() {
    let home_without = home_with(None).await;
    let tus = |home: &Home| {
        home.request(Method::POST, "/_wonton/files/uploads/")
            .header("tus-resumable", "1.0.0")
            .body(Body::empty())
            .unwrap()
    };
    let reply = home_without.send(tus(&home_without)).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), "service_unavailable");

    let dead = home_with(Some("127.0.0.1:1".to_owned())).await;
    let reply = dead.send(tus(&dead)).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), "service_unavailable");
}

#[tokio::test]
async fn tusd_outside_the_core_network_is_an_upstream_error() {
    let home = home_with(Some("192.0.2.10:8080".into())).await;
    let request = home
        .request(Method::POST, "/_wonton/files/uploads/")
        .header("tus-resumable", "1.0.0")
        .body(Body::empty())
        .unwrap();
    let reply = home.send(request).await;
    assert_eq!(reply.status, StatusCode::BAD_GATEWAY);
    assert_eq!(reply.error_kind(), "upstream_error");
}
