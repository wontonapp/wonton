//! Cookie 交换：落在宿主根路径、不泄漏 Referer、不缓存；收回后取不到。

use super::common::*;
use crate::clients::guests::COOKIE_NAME;
use hyper::header;

#[tokio::test]
async fn exchange_sets_host_cookie_and_no_referrer() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    let (guest, token) = home.guest(&id, Some("/room/abc")).await;
    let host = home.lan_host("guestapp");
    let reply = home.open(&host, "lan", &token).await;
    assert_eq!(reply.status, StatusCode::FOUND);
    assert_eq!(reply.location(), "/room/abc");
    assert_eq!(reply.headers[header::REFERER], "no-referrer");
    assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
    let cookie = reply
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .find(|value| value.starts_with(&format!("{COOKIE_NAME}=")))
        .expect("响应里要有访客 Cookie");
    assert!(cookie.contains("Path=/;"), "{cookie}");
    assert!(cookie.contains("Secure"), "{cookie}");
    assert!(cookie.contains("HttpOnly"), "{cookie}");
    assert!(cookie.contains("SameSite=Lax"), "{cookie}");
    assert!(cookie.contains("Max-Age="), "{cookie}");
    assert!(!cookie.contains("Domain="), "{cookie}");
    assert!(cookie.contains(&token), "{cookie}");

    // 不写落地路径时回首页。
    let (_, plain) = home.guest(&id, None).await;
    assert_eq!(home.open(&host, "lan", &plain).await.location(), "/");
    // 非 ASCII 的落地路径要编码进 `Location`，不能静默落回首页。
    let (_, chinese) = home.guest(&id, Some("/房间")).await;
    assert_eq!(
        home.open(&host, "lan", &chinese).await.location(),
        "/%E6%88%BF%E9%97%B4"
    );

    // 已经收回的链接 409。
    let revoke = home
        .api(
            Method::DELETE,
            &wonton_protocol::clients_guest_path(id.as_str(), &guest),
            "",
        )
        .await;
    assert_eq!(revoke.status, StatusCode::NO_CONTENT);
    let gone = home
        .api(
            Method::GET,
            &wonton_protocol::clients_guest_path(id.as_str(), &guest),
            "",
        )
        .await;
    assert_eq!(gone.status, StatusCode::CONFLICT);
    assert_eq!(gone.error_kind(), Some("entry_closed"));
}
