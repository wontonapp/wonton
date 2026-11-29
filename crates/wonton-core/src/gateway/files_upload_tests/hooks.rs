//! 钩子只来自 tusd 的地址，经隧道的不算。

use super::*;

#[tokio::test]
async fn hooks_only_come_from_tusd() {
    let (home, _, tusd) = home().await;
    let body = || hook_body("pre-create", &create_upload(10), Some("phone"));
    let elsewhere: SocketAddr = "192.0.2.1:1234".parse().unwrap();
    let reply = home.hook(elsewhere, body()).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_kind(), "permission_denied");

    // 来源地址对了，但它经隧道来。
    let request = hyper::Request::builder()
        .method(Method::POST)
        .uri("/")
        .header(hyper::header::HOST, FILE_HOOKS_HOST)
        .extension(ConnectInfo(tusd))
        .extension(TunnelPeer(SecretKey::generate().public()))
        .body(Body::from(body()))
        .unwrap();
    assert_eq!(home.send(request).await.status, StatusCode::FORBIDDEN);

    assert_eq!(home.hook(tusd, body()).await.status, StatusCode::OK);

    let unconfigured = home_with(None).await;
    let reply = unconfigured.hook(tusd, body()).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}
