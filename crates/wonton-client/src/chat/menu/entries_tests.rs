//! 菜单镜像跟着增量增删、按菜单项找消息。

use super::*;
use wonton_protocol::{
    MessageAction, MessageContent, SendState, TimelineContent, TimelineDiff, TimelineItem,
    TimelineMessage,
};

/// 行为：转发、撤回只认壳那边的列表里这一条现在的菜单，增量照样应用。
#[test]
fn the_menu_copy_follows_the_diffs() {
    let item = |id: &str, actions: Vec<MessageAction>| TimelineItem {
        id: id.to_owned(),
        content: TimelineContent::Message {
            message: TimelineMessage {
                mentions_me: false,
                unread_anchor: false,
                event_id: Some(format!("${id}:x")),
                sender_id: "@bot:x".to_owned(),
                sender_name: "Bot".to_owned(),
                is_own: false,
                timestamp_ms: 0,
                send_state: SendState::Sent,
                body: MessageContent::Redacted,
                edited: false,
                read_by: Vec::new(),
                reply: None,
                side_chat: None,
                preview: None,
                actions,
                group: None,
                receipt: None,
                starts_time_group: false,
                run: wonton_protocol::MessageRun::Alone,
                status: None,
                choices: None,
                sender_avatar: None,
            },
        },
    };
    let mut menus = Menus::default();
    menus.apply(&[TimelineDiff::Reset {
        items: vec![item("a", vec![MessageAction::Redact])],
    }]);
    let redact = |action: &MessageAction| matches!(action, MessageAction::Redact);
    assert_eq!(
        menus.event_with("a", redact).map(|id| id.to_string()),
        Some("$a:x".to_owned())
    );
    menus.apply(&[
        TimelineDiff::Set {
            index: 0,
            item: item("a", Vec::new()),
        },
        TimelineDiff::PushBack {
            item: item("b", vec![MessageAction::Forward]),
        },
    ]);
    assert_eq!(menus.event_with("a", redact), None);
    assert_eq!(menus.event_with("b", redact), None);
    assert!(
        menus
            .event_with("b", |action| matches!(action, MessageAction::Forward))
            .is_some()
    );
}
