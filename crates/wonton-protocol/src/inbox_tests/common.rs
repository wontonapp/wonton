//! 夹具：拼出带题目、选项和发送方的条目，供各行为测试用。

use crate::inbox::*;

pub(crate) fn option(id: &str, label: &str) -> InboxOption {
    InboxOption {
        id: id.into(),
        label: label.into(),
        description: None,
        recommended: false,
        preview: None,
    }
}

pub(crate) fn question(id: &str) -> InboxQuestion {
    InboxQuestion {
        id: id.into(),
        header: "目标盘".into(),
        question: "照片备份到哪块硬盘？".into(),
        multi_select: false,
        options: vec![option("nas", "NAS"), option("local", "主机自带的硬盘")],
        note_enabled: true,
        skippable: false,
    }
}

pub(crate) fn item(kind: InboxType, payload: InboxPayload) -> InboxItem {
    InboxItem {
        id: format!("{}-01J", kind.prefix().unwrap_or('x')),
        kind,
        status: InboxStatus::Pending,
        created_at_ms: 1,
        expires_at_ms: Some(2),
        sender: InboxSender {
            kind: InboxSenderKind::Agent,
            id: "app.hermes".into(),
            display_name: "Hermes".into(),
            avatar: None,
        },
        recipient: InboxRecipient::Person {
            username: "owner".into(),
        },
        title: "照片备份".into(),
        body: String::new(),
        source: None,
        level: None,
        blocking: true,
        dedupe_key: None,
        progress: None,
        snooze_until_ms: None,
        read_by: Vec::new(),
        answered_by: None,
        answered_at_ms: None,
        outcome: None,
        result: None,
        payload,
        raw_payload: None,
        answer: None,
        superseded_answers: Vec::new(),
    }
}

pub(crate) fn choice_item() -> InboxItem {
    item(
        InboxType::Choice,
        InboxPayload::Choice(ChoicePayload {
            questions: vec![question("q0")],
        }),
    )
}
