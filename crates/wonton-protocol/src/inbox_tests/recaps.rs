//! recap 的动作数受限；有问题时必须选动作，没问题时知道了就行。

use super::*;

/// 契约：recap 要有 1–2 个动作；有问题时必须选动作，没问题时可以知道了。
#[test]
fn recaps_need_one_or_two_actions() {
    let recap = |question: Option<&str>, actions: Vec<InboxAction>| {
        item(
            InboxType::Recap,
            InboxPayload::Recap(RecapPayload {
                summary: "已经挂载了，还缺证书。".into(),
                question: question.map(str::to_owned),
                actions,
            }),
        )
    };
    let action = |id: &str| InboxAction {
        id: id.into(),
        label: "继续".into(),
        style: InboxActionStyle::Primary,
        requires_comment: false,
    };
    assert!(validate_item(&recap(None, Vec::new())).is_err());
    validate_item(&recap(None, vec![action("a")])).unwrap();
    validate_item(&recap(None, vec![action("a"), action("b")])).unwrap();
    assert!(validate_item(&recap(None, vec![action("a"), action("b"), action("c")])).is_err());
    assert!(validate_item(&recap(Some("继续吗？"), Vec::new())).is_err());
    assert!(
        validate_item(&recap(
            Some("继续吗？"),
            vec![action("a"), action("b"), action("c")]
        ))
        .is_err()
    );
    // 动作 id/标签/样式/重复都要过 validate_actions，不能因为 recap 分支删了它就失守。
    assert!(
        validate_item(&recap(
            None,
            vec![InboxAction {
                id: "BAD".into(),
                label: "坏".into(),
                style: InboxActionStyle::Default,
                requires_comment: false
            }]
        ))
        .is_err()
    );
    assert!(
        validate_item(&recap(
            None,
            vec![InboxAction {
                id: "a".into(),
                label: String::new(),
                style: InboxActionStyle::Default,
                requires_comment: false
            }]
        ))
        .is_err()
    );
    assert!(
        validate_item(&recap(
            None,
            vec![InboxAction {
                id: "a".into(),
                label: "A".into(),
                style: InboxActionStyle::Other,
                requires_comment: false
            }]
        ))
        .is_err()
    );
    assert!(validate_item(&recap(None, vec![action("dup"), action("dup")])).is_err());

    let ack = InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Acknowledge,
        answers: Vec::new(),
        action_id: None,
        comment: None,
    };
    assert!(validate_answer(&recap(Some("继续吗？"), vec![action("go")]), &ack).is_err());
    validate_answer(&recap(None, vec![action("go")]), &ack).unwrap();
}
