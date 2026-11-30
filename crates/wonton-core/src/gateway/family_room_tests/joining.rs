//! 批准后只建一次家庭群，权限级别跟着角色分配和角色修改走。

use hyper::{Method, StatusCode};
use serde_json::json;

use super::common::*;

#[tokio::test]
async fn approved_family_joins_once_and_power_levels_follow_role_assignment_and_edits() {
    let f = Family::start().await;
    let (id, _) = f.pending("alice", "family");
    assert!(
        f.fake
            .state()
            .rooms
            .keys()
            .all(|id| id.as_str() == crate::matrix::fake::ADMIN_ROOM_ID)
    );
    let reply = f.approve(&id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    let room = f.room();
    {
        let state = f.fake.state();
        let created = &state.rooms[&room];
        assert!(!created.encrypted, "家庭群不加密");
        assert!(
            !state.room_state[&room]
                .events
                .contains_key(&("m.room.encryption".to_owned(), String::new())),
            "家庭群没有 m.room.encryption"
        );
        assert_eq!(
            state.room_state[&room].events[&("m.room.create".to_owned(), String::new())]["room_version"],
            "12"
        );
    }
    f.assert_people(&room, &[("alice", 0)]);
    let alice = f.matrix.login("alice", "Phone").await.unwrap();
    f.matrix
        .session(&alice)
        .send_message(
            &room,
            &json!({"msgtype": "m.text", "body": "before joining"}),
        )
        .await
        .unwrap();
    f.matrix.session(&alice).logout().await.unwrap();
    let reply = f.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    assert_eq!(f.room(), room);
    f.assert_people(&room, &[("alice", 0)]);
    for (role, level) in [("admin", 100), ("family", 0)] {
        let reply = f
            .call(
                Method::PUT,
                &wonton_protocol::member_role_path("alice"),
                json!({"role_id": role}),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
        assert_eq!(f.room(), room);
        f.assert_people(&room, &[("alice", level)]);
    }
    f.join("bob", "family").await;
    assert_eq!(f.room(), room);
    f.assert_people(&room, &[("alice", 0), ("bob", 0)]);
    let bob = f.matrix.login("bob", "Phone").await.unwrap();
    f.matrix
        .session(&bob)
        .send_message(
            &f.room(),
            &json!({"msgtype": "m.text", "body": "after joining"}),
        )
        .await
        .unwrap();
    f.matrix.session(&bob).logout().await.unwrap();
    assert_eq!(
        f.fake
            .state()
            .sent
            .iter()
            .map(|(target, _)| target.as_str())
            .collect::<Vec<_>>(),
        vec![room.as_str(), room.as_str()]
    );
    for manage_members in [true, false] {
        let reply = f
            .call(
                Method::PUT,
                &wonton_protocol::role_path("family"),
                json!({
                    "name": "Family role", "permissions": {"manage_members": manage_members}
                }),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
        let level = if manage_members { 100 } else { 0 };
        f.assert_people(&room, &[("alice", level), ("bob", level)]);
    }
}
