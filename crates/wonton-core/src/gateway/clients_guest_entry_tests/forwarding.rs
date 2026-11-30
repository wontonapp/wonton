//! 访客令牌不转给应用，身份类头被剥掉。

use super::common::*;

#[tokio::test]
async fn token_not_forwarded_and_identity_cookies_stripped() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_AND_HTTP, "guestapp", true, false);
    let (_, token) = home.guest(&id, None).await;
    let host = home.lan_host("guestapp");
    let cookie = format!(
        "{}; wonton_session=core; wonton_app=app; app_session=keep",
        Home::cookie_header(&token)
    );
    let reply = home
        .get(
            &host,
            "/room",
            &[
                ("x-wonton-entry", "lan"),
                ("cookie", &cookie),
                ("x-remote-user", "spoofed"),
                ("x-wonton-plugin", "spoofed"),
            ],
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    let hit = home.upstream_hits().last().unwrap().clone();
    assert_eq!(hit.uri, "/room");
    assert_eq!(hit.cookie(), "app_session=keep");
    assert!(!hit.has("x-remote-user"));
    assert!(!hit.has("x-wonton-plugin"));
    assert!(!hit.has("authorization"));
}
