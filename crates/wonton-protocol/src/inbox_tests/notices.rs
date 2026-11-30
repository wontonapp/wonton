//! 通知只收规定的链接，带动作时必须给 action_id。

use super::*;

/// 契约：通知只收三种链接、知道了就行；有动作时必须给 action_id。
#[test]
fn notices_and_actions_are_strict() {
    let notice = |link: Option<&str>, action: Option<InboxAction>| {
        item(
            InboxType::Notice,
            InboxPayload::Notice(NoticePayload {
                title: "备份失败".into(),
                body: "没有空间".into(),
                level: InboxLevel::Warning,
                link: link.map(str::to_owned),
                action,
            }),
        )
    };
    validate_item(&notice(None, None)).unwrap();
    validate_item(&notice(Some("wonton://plugins/immich"), None)).unwrap();
    validate_item(&notice(Some("ftp://x"), None)).unwrap_err();
    validate_item(&notice(
        None,
        Some(InboxAction {
            id: "retry".into(),
            label: "重试".into(),
            style: InboxActionStyle::Primary,
            requires_comment: false,
        }),
    ))
    .unwrap();

    let input = InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Action,
        answers: Vec::new(),
        action_id: Some("nope".into()),
        comment: None,
    };
    assert!(validate_answer(&notice(None, None), &input).is_err());
}
