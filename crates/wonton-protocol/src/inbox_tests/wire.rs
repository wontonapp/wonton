//! 线上形状：文档里的问法原样能解析，可空字段不出现，id 和路径有固定形状。

use super::*;

/// 契约：ADI-0119 第 3 节的问题卡 JSON 原样能解析，答案按 question_id。
#[test]
fn the_documented_ask_shape_round_trips() {
    let ask = json!({
        "title": "照片备份",
        "questions": [{
            "id": "q0",
            "header": "目标盘",
            "question": "照片备份到哪块硬盘？",
            "multi_select": false,
            "options": [
                {"id": "nas", "label": "NAS", "description": "容量大，慢一些", "recommended": true,
                 "preview": "<div>…</div>"},
                {"id": "local", "label": "主机自带的硬盘"}
            ],
            "note_enabled": true,
            "skippable": true
        }],
        "blocking": true,
        "expires_in_ms": 600000,
        "dedupe_key": "photo-backup-1"
    });
    let parsed: InboxAskRequest = serde_json::from_value(ask).unwrap();
    assert_eq!(parsed.questions.len(), 1);
    assert_eq!(parsed.dedupe_key.as_deref(), Some("photo-backup-1"));
    assert!(parsed.blocking);
    validate_choice(&ChoicePayload {
        questions: parsed.questions,
    })
    .unwrap();

    let answer = json!({
        "answer_id": "01J-answer",
        "action": "submit",
        "answers": [{"question_id": "q0", "selected": ["nas"], "note": "用 2 号盘"}]
    });
    let answer: InboxAnswerInput = serde_json::from_value(answer).unwrap();
    assert_eq!(answer.answers[0].selected, ["nas"]);
    validate_answer(&choice_item(), &answer).unwrap();
}

/// 契约：可空字段不出现时保持空，序列化回来也省掉。
#[test]
fn optional_fields_stay_off_the_wire() {
    let value: Value = serde_json::to_value(choice_item()).unwrap();
    assert!(value.get("level").is_none());
    assert!(value.get("answer").is_none());
    let parsed: InboxItem = serde_json::from_value(value).unwrap();
    assert_eq!(parsed, choice_item());
}

/// 契约：条目 id 带类型前缀，动作 id 只收小写。
#[test]
fn ids_have_a_stable_shape() {
    assert_eq!(inbox_item_path("q-1"), "/_wonton/api/inbox/q-1");
    assert_eq!(
        inbox_page_path("p-1", "tok"),
        "/_wonton/api/inbox/p-1/page?token=tok"
    );
    assert!(validate_item(&choice_item()).is_ok());
    let mut unknown = choice_item();
    unknown.id = "x-1".into();
    validate_item(&unknown).unwrap();
    let mut wrong = choice_item();
    wrong.id = "p-1".into();
    assert_eq!(
        validate_item(&wrong).unwrap_err().field(),
        "id 前缀和 type 不一致"
    );
    validate_action_id("x", "approve").unwrap();
    validate_action_id("x", "approve_2").unwrap();
    validate_action_id("x", "Approve").unwrap_err();
    validate_action_id("x", "").unwrap_err();
    validate_action_id("x", "a".repeat(33).as_str()).unwrap_err();
}
