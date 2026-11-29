use super::*;

/// 核心自己发的联系人请求推送不对应消息：不去取正文，直接是一张“等你确认”。
#[test]
fn a_contact_request_push_is_a_confirmation_without_a_message() {
    let payload = Payload::parse(
        br#"{"server":"s","room_id":"","event_id":"","contact_request":{
            "bot":{"plugin_id":"ai.nous.hermes","bot":"bob"},
            "user_id":"@hermes-alice:a.example","display_name":"Hermes",
            "keeper_display_name":"Alice"}}"#,
    )
    .unwrap();
    let shown = payload.contact_request().unwrap();
    assert_eq!(shown.category, NotificationCategory::Confirmation);
    assert_eq!(shown.sender.as_deref(), Some("Hermes"));
    let request = shown.contact_request.unwrap();
    assert_eq!(request.bot.bot, "bob");
    assert_eq!(request.keeper_display_name.as_deref(), Some("Alice"));

    let message =
        Payload::parse(br#"{"server":"s","room_id":"!room:test","event_id":"$e"}"#).unwrap();
    assert!(message.contact_request().is_none());
}

/// 确认卡片的推送只带 `server` 和 `confirmation` 两段（ADR-0016）：不是房间里的消息，没有 room/event。
#[test]
fn a_confirmation_push_has_no_room_or_event() {
    let payload = Payload::parse(
        br#"{"server":"s","confirmation":{"id":"abc","title":"Hermes wants to install Grafana","expires_at_ms":1}}"#,
    )
    .unwrap();
    assert_eq!(payload.server, "s");
    let confirmation = payload.confirmation.expect("带 confirmation 段");
    assert_eq!(confirmation.id, "abc");
    assert_eq!(confirmation.title, "Hermes wants to install Grafana");
    assert_eq!(confirmation.origin, None);
    // 带来源会话的也读得懂。
    let payload = Payload::parse(
        br#"{"server":"s","confirmation":{"id":"abc","title":"t","expires_at_ms":1,"origin":{"room_id":"!r:home.example"}}}"#,
    )
    .unwrap();
    let confirmation = payload.confirmation.expect("带 confirmation 段");
    assert_eq!(
        confirmation.origin.map(|origin| origin.room_id),
        Some("!r:home.example".to_owned())
    );
    // 消息推送照旧带 room_id 和 event_id，confirmation 缺省没有。
    let payload =
        Payload::parse(br#"{"server":"s","room_id":"!room:test","event_id":"$e"}"#).unwrap();
    assert!(payload.room_id.is_some());
    assert!(payload.confirmation.is_none());
}
