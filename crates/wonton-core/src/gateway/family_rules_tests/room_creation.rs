//! 建房：公开房间不放行，私有房间照转。

use super::*;

#[tokio::test]
async fn public_create_room_is_refused_on_both_entries() {
    let home = Home::start(SendLimits::default()).await;
    for (as_device, from) in [(true, "设备"), (false, "Bot")] {
        for body in [
            json!({"visibility": "public"}),
            json!({"preset": "public_chat"}),
            json!({"initial_state": [
                {"type": "m.room.join_rules", "state_key": "", "content": {"join_rule": "public"}}
            ]}),
        ] {
            let (status, headers, responded) = if as_device {
                home.device(Method::POST, "/_matrix/client/v3/createRoom", body)
                    .await
            } else {
                home.bot(Method::POST, "/_matrix/client/v3/createRoom", body)
                    .await
            };
            assert_eq!(status, StatusCode::FORBIDDEN, "{from} {responded}");
            assert_eq!(
                responded["errcode"],
                GatewayRefusal::PublicRoom.errcode(),
                "{from}"
            );
            assert_eq!(home.refusal(&headers), Some("public_room"), "{from}");
            assert!(
                home.fake
                    .state()
                    .rooms
                    .keys()
                    .all(|id| id.as_str() == crate::matrix::fake::ADMIN_ROOM_ID),
                "{from}：上游不该收到请求"
            );
        }
    }
}

#[tokio::test]
async fn private_create_room_is_forwarded() {
    let home = Home::start(SendLimits::default()).await;
    let (status, _, body) = home
        .device(
            Method::POST,
            "/_matrix/client/v3/createRoom",
            json!({"visibility": "private", "preset": "private_chat", "name": "家里的房间"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body["room_id"]
            .as_str()
            .is_some_and(|id| id.starts_with('!'))
    );
    assert_eq!(
        home.fake
            .state()
            .rooms
            .keys()
            .filter(|id| id.as_str() != crate::matrix::fake::ADMIN_ROOM_ID)
            .count(),
        1,
        "上游建了房间"
    );
}
