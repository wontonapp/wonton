//! 一条消息该有哪些菜单项，按菜单顺序。

use wonton_protocol::{MessageAction, MessageContent, QuotedMessage};

use super::super::rich;

/// 一条消息的菜单项，按菜单顺序。`event_id` 为空是还没发出去的本地回显；`quote` 是回复它时输入框上方画的引用。
pub(in crate::chat) fn message_actions(
    body: &MessageContent,
    event_id: Option<&str>,
    can_redact: bool,
    is_own: bool,
    quote: impl FnOnce(String) -> QuotedMessage,
) -> Vec<MessageAction> {
    let mut actions = Vec::new();
    let copied = match body {
        MessageContent::Text {
            body: text, blocks, ..
        } => Some((text, blocks)),
        MessageContent::Image { image } => image
            .caption
            .as_ref()
            .map(|caption| (&caption.body, &caption.blocks)),
        _ => None,
    };
    let copied = copied
        .filter(|(text, _)| !text.trim().is_empty())
        .map(|(_text, blocks)| MessageAction::Copy {
            text: rich::copy_text(blocks),
        });
    // 没发出去的走“重发”“取消发送”，不进这个菜单。
    let Some(event_id) = event_id else {
        actions.extend(copied);
        return actions;
    };
    let redacted = matches!(body, MessageContent::Redacted);
    if !redacted && !matches!(body, MessageContent::Confirmation { .. }) {
        actions.push(MessageAction::Reply {
            message: quote(event_id.to_owned()),
        });
    }
    actions.extend(copied);
    if is_own && let MessageContent::Text { body: text, .. } = body {
        actions.push(MessageAction::Edit { text: text.clone() });
    }
    if matches!(
        body,
        MessageContent::Text { .. } | MessageContent::Image { .. }
    ) {
        actions.push(MessageAction::Forward);
    }
    if !redacted && can_redact {
        actions.push(MessageAction::Redact);
    }
    actions
}
