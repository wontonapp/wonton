//! 菜单项的规则：按发送状态、内容、撤回权限给。

use super::super::rich;
use super::*;
use wonton_protocol::{MessageAction, MessageContent, QuotedContent, QuotedMessage};

fn kinds(
    body: &MessageContent,
    event_id: Option<&str>,
    can_redact: bool,
    is_own: bool,
) -> Vec<&'static str> {
    let quote = |event_id| QuotedMessage {
        event_id,
        sender_id: "@bot:x".to_owned(),
        sender_name: "Bot".to_owned(),
        content: QuotedContent::Other,
    };
    message_actions(body, event_id, can_redact, is_own, quote)
        .iter()
        .map(|action| match action {
            MessageAction::Copy { .. } => "copy",
            MessageAction::Reply { .. } => "reply",
            MessageAction::Edit { .. } => "edit",
            MessageAction::Forward => "forward",
            MessageAction::Redact => "redact",
        })
        .collect()
}

fn text() -> MessageContent {
    MessageContent::Text {
        body: "hi".to_owned(),
        blocks: rich::plain("hi", &Default::default()),
        files: Vec::new(),
    }
}

/// 行为：菜单按 ADR-0109 的顺序（回复、复制、编辑、转发、删除）和规则给；本地回显只能复制，已撤回的什么都没有，撤回看权限。
#[test]
fn the_menu_follows_send_state_content_and_power() {
    assert_eq!(kinds(&text(), None, true, true), ["copy"]);
    assert_eq!(
        kinds(&text(), Some("$a"), false, false),
        ["reply", "copy", "forward"]
    );
    assert_eq!(
        kinds(&text(), Some("$a"), true, true),
        ["reply", "copy", "edit", "forward", "redact"]
    );
    assert!(kinds(&MessageContent::Redacted, Some("$a"), true, true).is_empty());
    assert_eq!(
        kinds(&MessageContent::Undecryptable, Some("$a"), true, false),
        ["reply", "redact"]
    );
}
