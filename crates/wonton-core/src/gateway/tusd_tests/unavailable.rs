//! tusd 没在跑时如实报不可用，不和上游出错混成一个类别。

use super::*;

/// 端口上没人监听时如实说连不上，不和“上游出问题”混成一个类别。
#[tokio::test(flavor = "multi_thread")]
async fn a_tusd_that_is_not_running_shows_as_unavailable() {
    let port = free_port();
    let home = home_with(Some(format!("127.0.0.1:{port}"))).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (_entry, phone) = connect_phone(&home, listener).await;
    let request = phone
        .request(Method::POST, CORE, "/_wonton/files/uploads/")
        .header("x-wonton-files", "1")
        .header("tus-resumable", "1.0.0")
        .header("upload-length", "10")
        .header("upload-metadata", "filename YS5iaW4=")
        .body(Body::empty())
        .unwrap();
    let answer = Answer::read(phone.http().send(request).await.unwrap()).await;
    assert_eq!(
        answer.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        String::from_utf8_lossy(&answer.body)
    );
    assert_eq!(answer.header("x-wonton-error"), "service_unavailable");
}
