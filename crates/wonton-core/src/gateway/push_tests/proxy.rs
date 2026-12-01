//! 推送代理：只由 Matrix 服务器的地址调用，推送监听端口只暴露推送代理一个网关主机。

use super::common::*;
use super::*;

#[tokio::test]
async fn the_push_gateway_answers_only_the_matrix_server() {
    let mut home = Home::start().await;
    let (_, _, body) = home.register(Some(home.phone)).await;
    let pushkey = body["pushkey"].as_str().unwrap().to_owned();
    home.app = home.push_app.clone();
    home.plugins
        .register_source_for_test("app.echo", "172.30.1.0/24", Vec::new());

    // 只有计数的通知不转发，这里不碰推送服务。
    let (status, body) = home.notify(TUWUNEL, None, &pushkey).await;
    assert_eq!((status, body), (StatusCode::OK, json!({"rejected": []})));
    let (status, body) = home.notify(TUWUNEL, None, "guessed").await;
    assert_eq!(
        (status, body),
        (StatusCode::OK, json!({"rejected": ["guessed"]})),
        "不认识的 pushkey 回 rejected，Tuwunel 删掉这个 pusher"
    );

    // 只认 Tuwunel 的地址：插件网络里的容器、局域网、经隧道的设备都冒充不了它。
    for (from, peer, who) in [
        ("172.30.1.7:41000", None, "插件网络"),
        ("192.168.1.20:41000", None, "局域网"),
        (TUWUNEL, Some(home.phone), "经隧道的设备"),
    ] {
        let (status, body) = home.notify(from, peer, &pushkey).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{who}");
        assert_eq!(body["errcode"], "M_FORBIDDEN", "{who}");
    }

    let (status, _, body) = home
        .send(
            Method::GET,
            PUSH_HOST,
            "/_matrix/push/v1/notify",
            None,
            TUWUNEL,
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["errcode"], "M_UNRECOGNIZED");
    let (status, _, body) = home
        .send(
            Method::POST,
            PUSH_HOST,
            "/_matrix/push/v1/notify",
            None,
            TUWUNEL,
            json!({"not": "a notification"}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["errcode"], "M_BAD_JSON");
}

#[tokio::test]
async fn the_push_listener_does_not_expose_other_gateway_hosts() {
    let mut home = Home::start().await;
    home.app = home.push_app.clone();
    for host in [
        CORE,
        "matrix.wonton.localhost",
        "auth.wonton.localhost",
        "127.0.0.1",
        "other.example",
    ] {
        let (status, _, _) = home
            .send(
                Method::GET,
                host,
                "/_wonton/health",
                None,
                TUWUNEL,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{host}");
    }
}
