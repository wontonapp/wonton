//! Bot 注册 pusher：只许指向推送代理；转给 Tuwunel 的请求体就是检查过的那一份。

use super::common::*;
use super::*;

#[tokio::test]
async fn bots_may_only_register_pushers_that_point_at_the_push_proxy() {
    let home = Home::start().await;
    let bot = vec!["matrix.bot".parse().unwrap()];
    home.plugins
        .register_source_for_test("agent.echo", "172.30.1.0/24", bot);
    home.plugins.bot_records_for_test(
        &PluginId::parse("agent.echo").unwrap(),
        &[(
            "default",
            "@hermes:test",
            BotKeeper::User {
                username: "owner".to_owned(),
            },
            "bot-token",
        )],
    );
    let set = |host: &'static str, peer, from: &'static str, body: Value| {
        home.send(
            Method::POST,
            host,
            "/_matrix/client/v3/pushers/set",
            peer,
            from,
            body,
        )
    };
    let from_bot = |body| set("matrix.wonton.internal", None, "172.30.1.5:40000", body);

    let allowed = pusher(
        json!("http"),
        "http://push.wonton.internal/_matrix/push/v1/notify",
    );
    let (status, _, body) = from_bot(allowed.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["received"], allowed, "请求体完整地转给了 Tuwunel");
    let delete = json!({"kind": null, "app_id": "app.wonton", "pushkey": "k"});
    let (status, _, body) = from_bot(delete.clone()).await;
    assert_eq!(
        (status, &body["received"]),
        (StatusCode::OK, &delete),
        "删除照常放行"
    );
    // 指向外网的 pusher 会让 Tuwunel 替没有出网权限的 Bot 把通知推出去。
    for refused in [
        pusher(
            json!("http"),
            "https://attacker.example/_matrix/push/v1/notify",
        ),
        pusher(json!("http"), "http://hydra:4445/_matrix/push/v1/notify"),
        pusher(json!("email"), "mailto:owner@example.com"),
    ] {
        let (status, headers, reply) = from_bot(refused.clone()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
        assert_eq!(reply["errcode"], "M_FORBIDDEN");
        assert_eq!(error_kind(&headers), Some("permission_denied"));
    }
    let (status, _, reply) = from_bot(json!({"app_id": "app.wonton", "pushkey": "k"})).await;
    assert_eq!(
        (status, reply["errcode"].as_str()),
        (StatusCode::BAD_REQUEST, Some("M_BAD_JSON")),
        "缺 kind"
    );

    // 主人经隧道的设备不受限：Element X 这类客户端注册自己的推送网关。
    let element = pusher(json!("http"), "https://matrix.org/_matrix/push/v1/notify");
    let (status, _, body) = set(
        "matrix.wonton.localhost",
        Some(home.phone),
        "127.0.0.1:50000",
        element.clone(),
    )
    .await;
    assert_eq!((status, &body["received"]), (StatusCode::OK, &element));
}

/// 原文里重复的键：网关检查的是解析出来的那一份（`serde_json` 留最后一个），转给 Tuwunel 的也必须正好是这一份，
/// 不能让 Tuwunel 自己去解析原文、取到另一个地址。
#[tokio::test]
async fn a_bot_pusher_reaches_tuwunel_exactly_as_checked() {
    let home = Home::start().await;
    let bot = vec!["matrix.bot".parse().unwrap()];
    home.plugins
        .register_source_for_test("agent.echo", "172.30.1.0/24", bot);
    home.plugins.bot_records_for_test(
        &PluginId::parse("agent.echo").unwrap(),
        &[(
            "default",
            "@hermes:test",
            BotKeeper::User {
                username: "owner".to_owned(),
            },
            "bot-token",
        )],
    );
    let proxy = "http://push.wonton.internal/_matrix/push/v1/notify";
    let outside = "https://attacker.example/_matrix/push/v1/notify";
    let body = |first: &str, last: &str| {
        format!(
            r#"{{"kind":"http","app_id":"app.wonton","pushkey":"k","app_display_name":"Wonton","device_display_name":"Bot","lang":"zh-CN","data":{{"url":"{first}","url":"{last}"}}}}"#
        )
    };
    let set = |body: String| {
        home.send_raw(
            Method::POST,
            "matrix.wonton.internal",
            "/_matrix/client/v3/pushers/set",
            None,
            "172.30.1.5:40000",
            body,
        )
    };

    let (status, _, reply) = set(body(outside, proxy)).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let raw = reply["raw"].as_str().unwrap();
    assert_eq!(
        raw.matches("\"url\"").count(),
        1,
        "转过去的没有重复的键：{raw}"
    );
    assert_eq!(reply["received"]["data"]["url"], proxy);
    assert!(!raw.contains("attacker"), "{raw}");

    let (status, headers, _) = set(body(proxy, outside)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "检查的是留下来的那一个");
    assert_eq!(error_kind(&headers), Some("permission_denied"));
}
