//! 页面必须二选一来源，网络名单只收 https/wss 主机；有动作时不能只知道了。

use super::*;

/// 契约：页面必须二选一来源，网络名单只收 https/wss 主机。
#[test]
fn pages_need_one_source_and_clean_domains() {
    let page = |domains: Vec<String>| {
        item(
            InboxType::Page,
            InboxPayload::Page(PagePayload {
                resource_uri: Some("ui://photos/report/42".into()),
                file_id: None,
                caption: "这周的备份报告".into(),
                network_domains: domains,
                actions: Vec::new(),
            }),
        )
    };
    validate_item(&page(vec![])).unwrap();
    validate_item(&page(vec!["https://cdn.example.com".into()])).unwrap();
    validate_item(&page(vec!["wss://*.example.com:8443".into()])).unwrap();
    for bad in [
        "http://example.com",
        "https://example.com/path",
        "https://*example.com",
        "ftp://example.com",
        "https://",
    ] {
        assert!(
            validate_network_domains(&[bad.into()]).is_err(),
            "{bad} 应该被拒"
        );
    }
    let both = item(
        InboxType::Page,
        InboxPayload::Page(PagePayload {
            resource_uri: Some("ui://x".into()),
            file_id: Some("abc".into()),
            caption: "x".into(),
            network_domains: Vec::new(),
            actions: Vec::new(),
        }),
    );
    assert!(validate_item(&both).is_err());
}

/// 契约：page 有动作时不能只知道了；没动作时知道了就行。
#[test]
fn pages_with_actions_need_an_action() {
    let page = |actions: Vec<InboxAction>| {
        item(
            InboxType::Page,
            InboxPayload::Page(PagePayload {
                resource_uri: Some("ui://x".into()),
                file_id: None,
                caption: "报告".into(),
                network_domains: Vec::new(),
                actions,
            }),
        )
    };
    let ack = InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Acknowledge,
        answers: Vec::new(),
        action_id: None,
        comment: None,
    };
    validate_answer(&page(Vec::new()), &ack).unwrap();
    let with_action = page(vec![InboxAction {
        id: "approve".into(),
        label: "通过".into(),
        style: InboxActionStyle::Primary,
        requires_comment: false,
    }]);
    assert!(validate_answer(&with_action, &ack).is_err());
}
