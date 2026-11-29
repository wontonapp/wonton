//! 转发时丢掉客户端能伪造的头，换上网关自己的。

use super::*;

#[tokio::test]
async fn forwarding_replaces_what_the_client_could_forge() {
    let (home, fake, _) = home().await;
    let request = home
        .request(Method::POST, "/_wonton/files/uploads/")
        .header("tus-resumable", "1.0.0")
        .header("upload-length", "10")
        .header("x-wonton-device", "someone-else")
        .header("x-http-method-override", "DELETE")
        .header("x-forwarded-host", "evil.example")
        .body(Body::empty())
        .unwrap();
    let reply = home.send(request).await;
    assert_eq!(reply.status, StatusCode::CREATED);
    assert_eq!(
        reply.header(hyper::header::X_CONTENT_TYPE_OPTIONS),
        "nosniff"
    );
    assert_eq!(
        fake.header("x-wonton-device").as_deref(),
        Some(home.device.0.to_string().as_str())
    );
    assert_eq!(fake.header("x-http-method-override"), None);
    assert_eq!(fake.header("x-wonton-files"), None);
    assert_eq!(
        fake.header("x-forwarded-host").as_deref(),
        Some(format!("{}:18480", super::tests::CORE).as_str())
    );
    assert_eq!(fake.header("tus-resumable").as_deref(), Some("1.0.0"));
}
