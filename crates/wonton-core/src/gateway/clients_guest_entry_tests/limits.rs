//! 有效期默认值和上限、活动条数上限、落地路径必须同源。

use super::common::*;
use wonton_protocol::{GUEST_LINKS_MAX, GUEST_TTL_MAX};

#[tokio::test]
async fn ttl_default_and_max_checked() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    let body = serde_json::json!({"label": "长", "ttl_seconds": GUEST_TTL_MAX + 1});
    let too_long = home
        .api(
            Method::POST,
            &wonton_protocol::clients_guests_path(id.as_str()),
            &body.to_string(),
        )
        .await;
    assert_eq!(too_long.status, StatusCode::BAD_REQUEST);
    assert_eq!(too_long.error_kind(), Some("invalid_input"));

    let (_, token) = home.guest(&id, None).await;
    let created = home
        .api(
            Method::GET,
            &wonton_protocol::clients_guest_path(id.as_str(), "g-1"),
            "",
        )
        .await;
    assert_eq!(created.status, StatusCode::OK);
    let expires = created.json()["expires_at_ms"].as_u64().unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let span = expires - now;
    assert!(
        span > 4 * 3600 * 1000 - 10_000 && span <= 4 * 3600 * 1000,
        "{span}"
    );
    assert_eq!(
        created.json()["url"].as_str().unwrap(),
        format!(
            "https://guestapp.lan.home.example.test:{}/_wonton/guest/{token}",
            crate::clients::external_url::lan_port()
        )
    );
}

#[tokio::test]
async fn max_twenty_active_links() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    for _ in 0..GUEST_LINKS_MAX {
        let _ = home.guest(&id, None).await;
    }
    let body = serde_json::json!({"label": "多出来的", "ttl_seconds": 0});
    let extra = home
        .api(
            Method::POST,
            &wonton_protocol::clients_guests_path(id.as_str()),
            &body.to_string(),
        )
        .await;
    assert_eq!(extra.status, StatusCode::CONFLICT);
    assert_eq!(extra.error_kind(), Some("conflict"));
    let list = home
        .api(
            Method::GET,
            &wonton_protocol::clients_guests_path(id.as_str()),
            "",
        )
        .await;
    assert_eq!(list.json().as_array().unwrap().len(), GUEST_LINKS_MAX);
    assert!(list.json()[0]["url"].is_null());
}

#[tokio::test]
async fn landing_path_must_be_same_origin() {
    let home = Home::start().await;
    let id = home.register_guests(GUEST_ONLY, "guestapp", true, false);
    for path in ["room", "//elsewhere.test/room"] {
        let body = serde_json::json!({"label": "聚会", "ttl_seconds": 0, "path": path});
        let reply = home
            .api(
                Method::POST,
                &wonton_protocol::clients_guests_path(id.as_str()),
                &body.to_string(),
            )
            .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{path}");
    }
}
