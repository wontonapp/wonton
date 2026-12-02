//! 第三方请求原样保留路径、凭据和使用方身份，两个方向都能流式传。

use super::*;

#[tokio::test]
async fn third_party_requests_preserve_path_credentials_identity_and_bidirectional_streaming() {
    let (observed, received) = oneshot::channel();
    let (release_response, released_response) = oneshot::channel();
    let endpoint = streaming_provider(observed, released_response).await;
    let h = Harness::start(None).await;
    register(&h, "x-acme.ledger", "  wants: [x-acme.ledger]");
    source(&h);
    connect(&h, "x-acme.ledger", Endpoint::Tcp(endpoint));
    let (release_upload, released_upload) = oneshot::channel();
    let first = futures_util::stream::once(async {
        Ok::<_, std::convert::Infallible>(Bytes::from("first"))
    });
    let last = futures_util::stream::once(async move {
        released_upload.await.unwrap();
        Ok(Bytes::from("second"))
    });
    let body = Body::from_stream(futures_util::StreamExt::chain(first, last));
    let mut req = request(&h, "x-acme.ledger", "/api/%2Fentry?x=a%2Fb&x=two", body);
    req.headers_mut()
        .append("x-wonton-plugin", "app.second-spoof".parse().unwrap());
    req.headers_mut().insert(
        header::CONNECTION,
        "X-Wonton-Plugin, keep-alive".parse().unwrap(),
    );
    let http = h.http.clone();
    let pending = tokio::spawn(async move { http.send(req).await.unwrap() });
    let received = tokio::time::timeout(WAIT, received).await.unwrap().unwrap();
    assert_eq!(received.method, Method::POST);
    assert_eq!(received.path, "/api/%2Fentry?x=a%2Fb&x=two");
    assert_eq!(received.caller, ["app.consumer"]);
    assert_eq!(received.credential, "Bearer consumer-key");
    assert_eq!(received.first, "first");
    release_upload.send(()).unwrap();
    let response = tokio::time::timeout(WAIT, pending).await.unwrap().unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    let first = tokio::time::timeout(WAIT, body.frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(first.into_data().unwrap(), "data: first\n\n");
    release_response.send(()).unwrap();
    assert_eq!(body.collect().await.unwrap().to_bytes(), "data: last\n\n");
}
