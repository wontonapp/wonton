//! 重启重试失败的移除，只有家庭群真的不见了才重建。

use hyper::{Method, StatusCode};
use serde_json::json;

use super::common::*;

#[tokio::test]
async fn restart_retries_failed_removal_and_only_a_missing_room_is_recreated() {
    let f = Family::start().await;
    f.join("alice", "family").await;
    f.join("bob", "family").await;
    let room = f.room();
    f.fake.state().refuse_kicks = true;
    let reply = f
        .call(
            Method::POST,
            &wonton_protocol::member_removal_path("alice"),
            json!({"delete_home": false, "keep_bot_data": true}),
        )
        .await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert!(f.fake.state().rooms[&room].members.contains("@alice:test"));
    f.fake.state().refuse_kicks = false;
    let reopened = f.reopen();
    reopened.sync_family_room().await.unwrap();
    assert_eq!(f.room(), room);
    f.assert_people(&room, &[("bob", 0)]);
    f.fake.state().refuse_room_reads = true;
    let reply = f.retry().await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert_eq!(f.room(), room);
    f.fake.state().refuse_room_reads = false;
    f.fake.state().rooms.remove(&room);
    reopened.sync_family_room().await.unwrap();
    let replacement = f.room();
    assert_ne!(replacement, room);
    f.assert_people(&replacement, &[("bob", 0)]);
}
