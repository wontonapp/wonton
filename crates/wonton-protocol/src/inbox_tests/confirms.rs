//! 确认条目：固定同意和拒绝两档，只能答给的档；确认请求默认阻塞。

use super::*;

/// 契约：确认至少同意和拒绝两档；答案只能是给的档。
#[test]
fn confirms_carry_fixed_choices() {
    let confirm = item(
        InboxType::Confirm,
        InboxPayload::Confirm(ConfirmPayload {
            title: "安装 Immich？".into(),
            body: "需要 storage.share.photos。".into(),
            detail: None,
            risk: InboxRisk::High,
            choices: vec![
                ConfirmChoice {
                    action: ConfirmAction::Approve,
                    label: "允许".into(),
                },
                ConfirmChoice {
                    action: ConfirmAction::Deny,
                    label: "拒绝".into(),
                },
            ],
        }),
    );
    validate_item(&confirm).unwrap();
    let approve = InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Approve,
        answers: Vec::new(),
        action_id: None,
        comment: None,
    };
    validate_answer(&confirm, &approve).unwrap();
    let always = InboxAnswerInput {
        action: InboxAnswerAction::Always,
        ..approve.clone()
    };
    assert!(
        validate_answer(&confirm, &always).is_err(),
        "没给 always 档"
    );

    let mut only_approve = confirm.clone();
    let InboxPayload::Confirm(payload) = &mut only_approve.payload else {
        unreachable!()
    };
    payload.choices.truncate(1);
    assert_eq!(
        validate_item(&only_approve).unwrap_err().field(),
        "payload.choices"
    );
}

/// 契约：确认请求默认阻塞，可以显式关掉。
#[test]
fn confirm_requests_block_by_default() {
    let request: InboxConfirmRequest = serde_json::from_value(json!({
        "title": "装 Immich？", "body": "要 storage.share.photos"
    }))
    .unwrap();
    assert!(request.blocking);
}
