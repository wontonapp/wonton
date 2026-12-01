use serde_json::json;

use super::*;

#[test]
fn answers_and_states_have_a_stable_wire_format() {
    let answer: ConfirmationAnswer = serde_json::from_value(json!({"answer": "approve"})).unwrap();
    assert_eq!(answer.answer, Answer::Approve);
    let state = ConfirmationState::Failed {
        message: "x".into(),
    };
    assert_eq!(
        serde_json::to_value(&state).unwrap(),
        json!({"type": "failed", "message": "x"})
    );
    let state = ConfirmationState::Uncertain {
        message: "x".into(),
    };
    assert_eq!(
        serde_json::to_value(&state).unwrap(),
        json!({"type": "uncertain", "message": "x"})
    );
    assert_eq!(answer_path("abc"), "/_wonton/confirmations/abc");
}

/// 契约：核心比 App 新时，卡片多了不认识的按钮和字段也能解析，那个按钮落到 [`Answer::Unknown`]。
#[test]
fn a_newer_core_does_not_break_the_card() {
    let card: ConfirmationCard = serde_json::from_value(json!({
        "id": "abc",
        "state": {"type": "pending"},
        "title": "Hermes 想用 Grafana 的 query",
        "lines": [],
        "choices": [
            {"answer": "approve", "label": "允许"},
            {"answer": "ask_later", "label": "稍后再问"},
            {"answer": "reject", "label": "拒绝"},
        ],
        "expires_at_ms": 1,
        "window": {"expires_at_ms": 2, "allowed": 1, "ended": "new_reason"},
        "plugin_id": "app.rss",
        "requester": {"type": "bot", "bot": {"plugin_id": "app.hermes", "bot": "owner"}, "user_id": "@hermes:s"},
        "origin": {"room_id": "!r:s", "thread_id": "$root"},
        "extra": {"expires_at_ms": 2},
    }))
    .unwrap();
    let answers: Vec<_> = card.choices.iter().map(|choice| choice.answer).collect();
    assert_eq!(answers, [Answer::Approve, Answer::Unknown, Answer::Reject]);
    assert_eq!(card.window.unwrap().ended, Some(WindowEnd::Unknown));
    assert_eq!(card.plugin_id.as_deref(), Some("app.rss"));
    assert_eq!(card.origin.unwrap().thread_id.as_deref(), Some("$root"));
}

/// 契约：`choice_id` 是可选的，没有时线上不出现，`Answer` 的方向不变。
#[test]
fn a_choice_is_told_apart_by_its_id() {
    let plain = CardChoice {
        answer: Answer::Approve,
        label: "允许".into(),
        choice_id: None,
    };
    assert_eq!(json!(plain), json!({"answer": "approve", "label": "允许"}));
    let always: CardChoice = serde_json::from_value(json!({
        "answer": "approve",
        "label": "总是允许",
        "choice_id": "opaque-2",
    }))
    .unwrap();
    assert_eq!(always.answer, Answer::Approve);
    assert_eq!(always.choice_id.as_deref(), Some("opaque-2"));

    let answer = ConfirmationAnswer {
        answer: Answer::Approve,
        choice_id: Some("opaque-2".into()),
        secrets: crate::SecretValues::new(),
        settings: crate::SettingValues::new(),
        devices: Vec::new(),
    };
    assert_eq!(
        json!(answer),
        json!({"answer": "approve", "choice_id": "opaque-2", "secrets": {}, "settings": {}})
    );
    let answer: ConfirmationAnswer = serde_json::from_value(json!({"answer": "reject"})).unwrap();
    assert_eq!(answer.choice_id, None);
    assert!(answer.secrets.is_empty(), "旧 App 不带密钥表，按空算");

    let answer: ConfirmationAnswer = serde_json::from_value(json!({
        "answer": "approve",
        "secrets": {"brave_key": "s3cret"},
    }))
    .unwrap();
    assert_eq!(answer.secrets["brave_key"].expose(), "s3cret");
    assert_eq!(
        format!("{:?}", answer.secrets["brave_key"]),
        "<redacted>",
        "回答里填的值不泄露"
    );
}

/// 契约：卡片的 JSON 形状。
#[test]
fn cards_round_trip_through_json() {
    let card: ConfirmationCard = serde_json::from_value(json!({
        "id": "abc",
        "state": {"type": "pending"},
        "title": "Alex 的服务器想和你的服务器连接",
        "lines": [],
        "choices": [
            {"answer": "approve", "label": "同意"},
            {"answer": "reject", "label": "拒绝"},
        ],
        "expires_at_ms": 1,
    }))
    .unwrap();
    assert_eq!(card.title, "Alex 的服务器想和你的服务器连接");
    assert_eq!(card.requester, None, "核心自己发起的卡片没有发起者");
    assert_eq!(card.category, None, "旧核心的卡片没有类别");
    assert_eq!(card.origin, None, "没有会话的卡片只在列表里");
    let list: ConfirmationList =
        serde_json::from_value(json!({"confirmations": [json!(card)]})).unwrap();
    assert_eq!((list.finished.len(), list.revision), (0, 0));
}

/// 契约：类别带着壳要用的字段；不认识的类别落到 `Other`，卡片照样解析。
#[test]
fn categories_carry_their_fields_and_fall_back_to_other() {
    let limit = ConfirmationCategory::ChainLimitReached {
        chain: "c-1".into(),
        kind: crate::ChainLimitKind::Rounds,
    };
    assert_eq!(
        json!(limit),
        json!({"type": "chain_limit_reached", "chain": "c-1", "kind": "rounds"})
    );
    assert_eq!(
        serde_json::from_value::<ConfirmationCategory>(json!(limit)).unwrap(),
        limit
    );
    assert_eq!(
        serde_json::from_value::<ConfirmationCategory>(json!({"type": "sms"})).unwrap(),
        ConfirmationCategory::Other
    );
}

#[test]
fn tool_cards_preserve_unknown_targets_and_unknown_impacts() {
    let parse = |impact| {
        serde_json::from_value::<ConfirmationCategory>(json!({
            "type": "tool_call",
            "tool": {
                "name": "remove",
                "plugin_title": "Notes",
                "arguments": "{\"id\":42}",
                "impact": impact,
                "runs_as_root": false
            }
        }))
        .unwrap()
    };
    for (wire, expected) in [
        (
            json!({"type":"destructive", "target":null}),
            ConfirmationToolImpact::Destructive { target: None },
        ),
        (
            json!({"type":"destructive", "target":"Shopping list"}),
            ConfirmationToolImpact::Destructive {
                target: Some("Shopping list".into()),
            },
        ),
        (
            json!({"type":"future_impact"}),
            ConfirmationToolImpact::Other,
        ),
    ] {
        let ConfirmationCategory::ToolCall { tool } = parse(wire) else {
            panic!("lost tool card")
        };
        assert_eq!(tool.impact, expected);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&tool.arguments).unwrap(),
            json!({"id":42})
        );
    }
}

#[test]
fn the_wider_approval_has_a_wire_name() {
    assert_eq!(json!(Answer::ApproveWider), json!("approve_wider"));
}

#[test]
fn a_window_has_a_stable_wire_format() {
    assert_eq!(json!(Answer::AllowWindow), json!("allow_window"));
    let window = ConfirmationWindow {
        expires_at_ms: 2,
        allowed: None,
        ended: Some(WindowEnd::CoreRestarted),
    };
    assert_eq!(
        json!(window),
        json!({"expires_at_ms": 2, "allowed": null, "ended": "core_restarted"})
    );
    assert_eq!(window_path("abc"), "/_wonton/confirmations/abc/window");
}
