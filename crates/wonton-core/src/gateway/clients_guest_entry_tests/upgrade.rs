//! 已升级的连接：关开关、收回链接都立即断开；访客 Cookie 只在范围内压过入口密码。

use super::common::*;
use std::time::Duration;
use tokio::io::AsyncReadExt;

#[tokio::test]
async fn closing_the_entry_drops_the_guest_websocket() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    let (_, token) = home.guest(&id, None).await;
    let host = home.lan_host("guestapp");
    let mut stream = connect_upgraded(&home, &host, &Home::cookie_header(&token)).await;
    let switched = home.switch(id.as_str(), "lan", false).await;
    assert_eq!(switched.status, StatusCode::OK, "{}", switched.text());
    let mut closed = Vec::new();
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut closed)).await;
    assert!(read.is_ok(), "关开关后访客连接也应断开");
}

#[tokio::test]
async fn guest_cookie_beats_entry_auth_only_inside_scope() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_AND_HTTP, "guesthttp", true, false);
    let (_guest, token) = home.guest(&id, Some("/room")).await;
    let host = home.lan_host("guesthttp");
    let cookie = Home::cookie_header(&token);

    let inside = home
        .get(
            &host,
            "/room",
            &[("x-wonton-entry", "lan"), ("cookie", &cookie)],
        )
        .await;
    assert_eq!(inside.status, StatusCode::OK);

    // 范围外退回入口自己的密码：没带 Basic 就是 401。
    let outside = home
        .get(
            &host,
            "/elsewhere",
            &[("x-wonton-entry", "lan"), ("cookie", &cookie)],
        )
        .await;
    assert_eq!(outside.status, StatusCode::UNAUTHORIZED);

    // 收回后已升级的连接立即断，下一个请求也不放行。整站链接才管得到 `/ws`。
    let (whole, whole_token) = home.guest(&id, None).await;
    let mut stream = connect_upgraded(&home, &host, &Home::cookie_header(&whole_token)).await;
    let revoke = home
        .api(
            Method::DELETE,
            &wonton_protocol::clients_guest_path(id.as_str(), &whole),
            "",
        )
        .await;
    assert_eq!(revoke.status, StatusCode::NO_CONTENT);
    let mut closed = Vec::new();
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut closed)).await;
    assert!(read.is_ok(), "收回后连接应立即断开");
}
