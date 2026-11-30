//! 错的令牌计数、过期与收回后下一个请求即失效、Cookie 只在声明范围内管用。

use super::common::*;
use std::time::Duration;

#[tokio::test]
async fn wrong_token_counted_and_expiry_drops_next_request() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    let host = home.lan_host("guestapp");
    // 错的令牌带计数头，入口容器据此封来源。
    let wrong = home.open(&host, "lan", "not-a-token").await;
    assert_eq!(wrong.status, StatusCode::FORBIDDEN);
    assert_eq!(wrong.headers["x-wonton-auth-failure"], "1");

    // 过期的链接下一个请求就失效。
    let body = serde_json::json!({"label": "一分钟", "ttl_seconds": 1});
    let reply = home
        .api(
            Method::POST,
            &wonton_protocol::clients_guests_path(id.as_str()),
            &body.to_string(),
        )
        .await;
    let url = reply.json()["url"].as_str().unwrap().to_owned();
    let token = url.rsplit('/').next().unwrap();
    assert_eq!(
        home.open(&host, "lan", token).await.status,
        StatusCode::FOUND
    );
    let started = reply.json()["id"].as_str().unwrap().to_owned();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let after = home
        .get(
            &host,
            "/room",
            &[
                ("x-wonton-entry", "lan"),
                ("cookie", &Home::cookie_header(token)),
            ],
        )
        .await;
    assert_eq!(after.status, StatusCode::FORBIDDEN);
    let gone = home
        .api(
            Method::GET,
            &wonton_protocol::clients_guest_path(id.as_str(), &started),
            "",
        )
        .await;
    assert_eq!(gone.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn guest_only_plugin_rejects_without_cookie_and_outside_scope() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    let (_, token) = home.guest(&id, Some("/room")).await;
    let host = home.lan_host("guestapp");
    let entries = [("x-wonton-entry", "lan")];

    // 没 Cookie：到不了应用。
    let none = home.get(&host, "/room", &entries).await;
    assert_eq!(none.status, StatusCode::FORBIDDEN);
    assert!(home.upstream_hits().is_empty());

    // Cookie 在，但请求在声明范围外：同样到不了。
    let cookie = Home::cookie_header(&token);
    let outside = home
        .get(
            &host,
            "/elsewhere",
            &[("x-wonton-entry", "lan"), ("cookie", &cookie)],
        )
        .await;
    assert_eq!(outside.status, StatusCode::FORBIDDEN);
    assert!(home.upstream_hits().is_empty());

    // 范围内放行。
    let inside = home
        .get(
            &host,
            "/room/abc",
            &[("x-wonton-entry", "lan"), ("cookie", &cookie)],
        )
        .await;
    assert_eq!(inside.status, StatusCode::OK);
}

#[tokio::test]
async fn revoked_link_is_a_403_invalid_page() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    let (guest, token) = home.guest(&id, None).await;
    let host = home.lan_host("guestapp");
    let revoke = home
        .api(
            Method::DELETE,
            &wonton_protocol::clients_guest_path(id.as_str(), &guest),
            "",
        )
        .await;
    assert_eq!(revoke.status, StatusCode::NO_CONTENT);
    let after = home
        .get(
            &host,
            "/room",
            &[
                ("x-wonton-entry", "lan"),
                ("cookie", &Home::cookie_header(&token)),
            ],
        )
        .await;
    assert_eq!(after.status, StatusCode::FORBIDDEN);
    assert_eq!(after.error_kind(), Some("entry_closed"));
}
