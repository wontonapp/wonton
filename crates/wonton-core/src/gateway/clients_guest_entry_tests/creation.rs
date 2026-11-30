//! 只有声明了 `webui.guests` 的插件能建链接，总开关关着时报入口关闭。

use super::common::*;

#[tokio::test]
async fn guests_only_for_declared_plugins() {
    let home = Home::start().await;
    let guests = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    home.register(ENTRY_APP, "plainapp", true, false);
    let guest_host = home.lan_host("guestapp");
    let plain_host = home.lan_host("plainapp");

    assert_eq!(
        home.open(&guest_host, "lan", "nothing").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        home.open(&plain_host, "lan", "nothing").await.status,
        StatusCode::NOT_FOUND
    );
    // 接口：没声明的一律 404。
    let post = serde_json::json!({"label": "聚会", "ttl_seconds": 0});
    for id in ["io.wonton.test.entry", "io.wonton.test.missing"] {
        let reply = home
            .api(
                Method::POST,
                &wonton_protocol::clients_guests_path(id),
                &post.to_string(),
            )
            .await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{id}");
    }
    let reply = home
        .api(
            Method::POST,
            &wonton_protocol::clients_guests_path(guests.as_str()),
            &post.to_string(),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED);
}

#[tokio::test]
async fn entry_closed_without_entry() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", false, false);
    let post = serde_json::json!({"label": "聚会", "ttl_seconds": 0});
    let closed = home
        .api(
            Method::POST,
            &wonton_protocol::clients_guests_path(id.as_str()),
            &post.to_string(),
        )
        .await;
    assert_eq!(closed.status, StatusCode::CONFLICT);
    assert_eq!(closed.error_kind(), Some("entry_closed"));

    // 先确认 guest-only 真能走 apply（不被当成“没这个能力”）：总开关开着时打开，公网证书列表里有这个标签。
    let opened = home.switch(id.as_str(), "public", true).await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.text());
    assert_eq!(opened.json()["blocked"], serde_json::Value::Null);
    assert_eq!(opened.json()["guests"], true);
    assert_eq!(opened.json()["auth"], "app");
    assert_eq!(opened.json()["entries"].as_array().unwrap().len(), 2);
    assert!(
        home.crt_list("public").contains("guestapp."),
        "{}",
        home.crt_list("public")
    );
    // 再关掉总开关：开关留着，但如实报 public_access_off，链接建不了。
    home.gateway
        .public_access
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let closed = home.switch(id.as_str(), "public", true).await;
    assert_eq!(closed.status, StatusCode::OK, "{}", closed.text());
    assert_eq!(closed.json()["blocked"], "public_access_off");
    let off = home
        .api(
            Method::POST,
            &wonton_protocol::clients_guests_path(id.as_str()),
            &post.to_string(),
        )
        .await;
    assert_eq!(off.status, StatusCode::CONFLICT);
    assert_eq!(off.error_kind(), Some("entry_closed"));
}
