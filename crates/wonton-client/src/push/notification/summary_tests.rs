use serde_json::json;
use wonton_matrix::{OwnedEventId, OwnedRoomId, OwnedUserId};

use super::super::payload::Payload;
use super::*;

fn custom(field: Value) -> Map<String, Value> {
    [(NOTICE_FIELD.to_owned(), field)].into_iter().collect()
}

fn field() -> Value {
    json!({
        "plugin_id": "app.example.monitor",
        "plugin_name": "Monitor",
        "level": "warning",
        "title": "磁盘快满了",
    })
}

/// 邀请和没带发送者的推送只给类别，通知上的话由壳写。
#[test]
fn invites_and_unknown_senders_are_left_for_the_shell_to_word() {
    let owner: OwnedUserId = "@owner:test".parse().unwrap();
    let room: OwnedRoomId = "!room:test".parse().unwrap();
    let event: OwnedEventId = "$invite".parse().unwrap();
    let invite = Notification {
        sender: "@friend:test".parse().unwrap(),
        sender_name: "Friend".into(),
        room_name: Some("Family".into()),
        body: MessageBody::Other {
            kind: "m.room.member".into(),
        },
        custom: Map::new(),
    };
    let shown = push_notification(None, &owner, &room, &event, invite).unwrap();
    assert_eq!(shown.content, PushContent::Invite);
    assert_eq!(shown.sender.as_deref(), Some("Friend"));

    let payload =
        Payload::parse(br#"{"server":"s","room_id":"!room:test","event_id":"$e"}"#).unwrap();
    let unavailable = payload.unavailable(ChatFailure::TransportUnavailable, "offline".into());
    assert_eq!(unavailable.sender, None);
}

#[test]
fn only_the_core_accounts_structured_messages_are_plugin_notices() {
    let owner: OwnedUserId = "@owner:test".parse().unwrap();
    let core: OwnedUserId = "@wonton-core:test".parse().unwrap();
    let stranger: OwnedUserId = "@stranger:test".parse().unwrap();
    assert!(plugin_notice(&owner, &core, &custom(field())).is_some());
    // 别人发的同样结构当普通消息。
    assert!(plugin_notice(&owner, &stranger, &custom(field())).is_none());
    // 别的服务器上同名账号发的也不是。
    let other_server: OwnedUserId = "@wonton-core:other.example".parse().unwrap();
    assert!(plugin_notice(&owner, &other_server, &custom(field())).is_none());
    // 核心发的、读不懂的当普通消息。
    assert!(plugin_notice(&owner, &core, &custom(json!({"level": "warning"}))).is_none());
    // 没有这个字段的是普通消息。
    assert!(plugin_notice(&owner, &core, &Map::new()).is_none());
}
