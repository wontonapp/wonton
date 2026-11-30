//! 朋友不进家庭群，即使它有管理成员的权限；移出家人会踢掉。

use hyper::{Method, StatusCode};
use serde_json::json;

use super::common::*;

#[tokio::test]
async fn friends_stay_out_even_with_manage_members_and_removal_kicks_family() {
    let f = Family::start().await;
    f.join("guest", "friend").await;
    assert!(
        f.fake
            .state()
            .rooms
            .keys()
            .all(|id| id.as_str() == crate::matrix::fake::ADMIN_ROOM_ID)
    );
    f.join("alice", "family").await;
    let room = f.room();
    let reply = f
        .call(
            Method::PUT,
            &wonton_protocol::role_path("friend"),
            json!({
                "name": "Guest manager", "permissions": {"manage_members": true}
            }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    f.assert_people(&room, &[("alice", 0)]);
    let reply = f
        .call(
            Method::PUT,
            &wonton_protocol::member_role_path("guest"),
            json!({"role_id": "family"}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    f.assert_people(&room, &[("alice", 0), ("guest", 0)]);
    let reply = f
        .call(
            Method::PUT,
            &wonton_protocol::member_role_path("guest"),
            json!({"role_id": "friend"}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    f.assert_people(&room, &[("alice", 0)]);
    let reply = f
        .call(
            Method::POST,
            &wonton_protocol::member_removal_path("alice"),
            json!({"delete_home": false, "keep_bot_data": true}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    f.assert_people(&room, &[]);
    assert!(f.fake.state().rooms[&room].left.contains("@alice:test"));
}
