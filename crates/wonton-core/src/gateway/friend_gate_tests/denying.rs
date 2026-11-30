//! `Deny` 角色邀请家外的人，出站邀请在网关就被 403 挡下；邀请家里人不过这道门。

use hyper::{Method, StatusCode};
use serde_json::{Value, json};

use super::common::*;

pub(super) fn create_room(invitees: &[&str]) -> Value {
    json!({"is_direct": true, "invite": invitees, "preset": "trusted_private_chat"})
}

pub(super) fn deny_role(rig: &Rig) -> wonton_protocol::RoleDraft {
    let _ = rig;
    wonton_protocol::RoleDraft {
        name: "锁死的".into(),
        permissions: wonton_protocol::Permissions {
            add_friends: wonton_protocol::Gate::Deny,
            ..wonton_protocol::Permissions::strictest()
        },
    }
}

#[tokio::test]
async fn a_deny_role_member_cannot_invite_people_outside_the_home() {
    let rig = start().await;
    let device = rig.member_device("kid");
    let role = rig.roles.create(&deny_role(&rig)).unwrap();
    rig.members.set_role("kid", &role.id).unwrap();
    let baseline = rig.fake.state().rooms.len();

    for path in [
        "/_matrix/client/v3/createRoom".to_owned(),
        "/_matrix/client/v3/rooms/!somewhere%3Atest/invite".to_owned(),
    ] {
        let body = if path.ends_with("/createRoom") {
            create_room(&[REMOTE])
        } else {
            json!({"user_id": REMOTE})
        };
        let (status, body) = rig
            .matrix(device, Method::POST, &path, KID_TOKEN, body)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert_eq!(body["errcode"], "M_FORBIDDEN");
    }
    assert_eq!(
        rig.fake.state().rooms.len(),
        baseline,
        "邀请不该到得了 Tuwunel"
    );
}

#[tokio::test]
async fn inviting_local_people_is_not_gated_by_add_friends() {
    let rig = start().await;
    let device = rig.member_device("kid");
    let role = rig.roles.create(&deny_role(&rig)).unwrap();
    rig.members.set_role("kid", &role.id).unwrap();
    let baseline = rig.fake.state().rooms.len();

    let (status, body) = rig
        .matrix(
            device,
            Method::POST,
            "/_matrix/client/v3/createRoom",
            KID_TOKEN,
            create_room(&[LOCAL]),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["room_id"].as_str().is_some());
    assert_eq!(rig.fake.state().rooms.len(), baseline + 1);
}
