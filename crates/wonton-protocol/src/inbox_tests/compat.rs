//! 未知类型、未知状态和旧数据缺字段都收住，未知载荷原样留着。

use super::*;

/// 契约：未知类型和未知状态落到 `Other`，条目照常解析出已知字段。
#[test]
fn unknown_types_and_statuses_fall_back_to_other() {
    assert_eq!(
        serde_json::from_value::<InboxType>(json!("form")).unwrap(),
        InboxType::Other
    );
    assert_eq!(
        serde_json::from_value::<InboxStatus>(json!("snoozed")).unwrap(),
        InboxStatus::Other
    );
    assert_eq!(
        serde_json::from_value::<InboxAnswerAction>(json!("reject")).unwrap(),
        InboxAnswerAction::Other
    );
    assert_eq!(InboxType::Other.prefix(), None);
    assert_eq!(InboxType::from_prefix('q'), Some(InboxType::Choice));
    assert_eq!(InboxType::from_prefix('x'), None);
}

/// 契约：旧核心的条目缺可选字段也能解析，新 App 把缺的当默认值。
#[test]
fn old_items_without_optional_fields_parse() {
    let bare = json!({
        "id": "q-1",
        "type": "choice",
        "status": "pending",
        "created_at_ms": 1,
        "sender": {"kind": "agent", "id": "app.hermes", "display_name": "Hermes"},
        "title": "照片备份",
        "payload": {"type": "choice", "payload": {"questions": [{
            "id": "q0", "header": "目标盘", "question": "备份到哪？",
            "options": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]
        }]}}
    });
    let parsed: InboxItem = serde_json::from_value(bare).unwrap();
    assert_eq!(parsed.recipient, InboxRecipient::Other);
    assert_eq!(parsed.expires_at_ms, None);
    assert!(!parsed.blocking);
    assert!(parsed.answer.is_none());
    assert_eq!(parsed.payload.kind(), InboxType::Choice);
}

/// 契约：未知载荷类型解析成 Other；类型和载荷不一致的条目校验失败。
#[test]
fn unknown_payload_is_other() {
    let payload: InboxPayload = serde_json::from_value(json!({
        "type": "form",
        "payload": {"fields": [{"id": "name", "label": "名字"}]}
    }))
    .unwrap();
    let InboxPayload::Other(raw) = payload else {
        panic!("未知 tag 要收住载荷");
    };
    assert_eq!(raw["fields"][0]["label"], "名字");
    assert_eq!(
        serde_json::to_value(InboxPayload::Other(raw.clone())).unwrap(),
        json!({"type": "other"})
    );
    let item_json = json!({
        "id": "f-1", "type": "form", "status": "pending", "created_at_ms": 1,
        "sender": {"kind": "agent", "id": "app.hermes", "display_name": "Hermes"},
        "title": "表单",
        "payload": {"type": "form", "payload": {"fields": [{"id": "name", "label": "名字"}]}},
        "raw_payload": {"type": "form", "payload": {"fields": []}}
    });
    let item: InboxItem = serde_json::from_value(item_json).unwrap();
    assert!(matches!(item.payload, InboxPayload::Other(_)));
    assert_eq!(item.raw_payload.unwrap()["type"], "form");
    let mut mismatch = choice_item();
    mismatch.kind = InboxType::Page;
    mismatch.id = "p-1".into();
    assert_eq!(
        validate_item(&mismatch).unwrap_err().field(),
        "Page 的条目的载荷是 Choice"
    );
}
