//! 建群或权限同步失败会报错，不装作成功；重试会接着保存下来的批准走，不重新邀请。

use hyper::{Method, StatusCode};
use serde_json::json;
use wonton_protocol::MemberStatus;

use super::common::*;

#[tokio::test]
async fn failed_creation_is_reported_and_retry_uses_saved_approval_without_reinviting() {
    let f = Family::start().await;
    let (id, _) = f.pending("alice", "family");
    f.fake.state().refuse_rooms = true;
    let reply = f.approve(&id).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert_eq!(reply.error_kind(), Some("matrix_unavailable"));
    assert_eq!(
        f.gateway.members.get("alice").unwrap().status,
        MemberStatus::Joined
    );
    assert!(
        f.fake
            .state()
            .rooms
            .keys()
            .all(|id| id.as_str() == crate::matrix::fake::ADMIN_ROOM_ID)
    );
    f.fake.state().refuse_rooms = false;
    let reply = f.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    let room = f.room();
    f.assert_people(&room, &[("alice", 0)]);
    let reply = f.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(f.room(), room);
}

#[tokio::test]
async fn failed_role_sync_does_not_look_successful_and_next_change_reconciles_everyone() {
    let f = Family::start().await;
    f.join("alice", "family").await;
    let room = f.room();
    f.fake.state().refuse_power_levels = true;
    let reply = f
        .call(
            Method::PUT,
            &wonton_protocol::member_role_path("alice"),
            json!({"role_id": "admin"}),
        )
        .await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert_eq!(f.gateway.members.get("alice").unwrap().role_id, "admin");
    f.assert_people(&room, &[("alice", 0)]);
    f.fake.state().refuse_power_levels = false;
    f.join("bob", "family").await;
    f.assert_people(&room, &[("alice", 100), ("bob", 0)]);
    f.fake.state().refuse_power_levels = true;
    let reply = f
        .call(
            Method::PUT,
            &wonton_protocol::role_path("admin"),
            json!({
                "name": "No member management", "permissions": {"manage_members": false}
            }),
        )
        .await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    f.fake.state().refuse_power_levels = false;
    let reply = f.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    f.assert_people(&room, &[("alice", 0), ("bob", 0)]);
}
