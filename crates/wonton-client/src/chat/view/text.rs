use wonton_l10n::l10n;
use wonton_matrix::MessageBody;
use wonton_protocol::{FileLinks, MessageSummary, extract_file_links};

use super::super::links::LinkTargets;
use super::super::rich;
use crate::l10n::{CATALOG, language};

/// 消息的摘要：房间列表的预览用它。推送的正文是字符串，由 `push::notification` 转换。
pub(crate) fn summary(body: MessageBody, is_own: bool, links: &LinkTargets) -> MessageSummary {
    match body {
        MessageBody::Text(text) | MessageBody::Notice(text) => {
            let FileLinks { body, files } = extract_file_links(&text);
            if body.is_empty() && !files.is_empty() {
                MessageSummary::Files
            } else if is_own {
                MessageSummary::Text { text: body }
            } else {
                MessageSummary::Text {
                    text: rich::flatten(&rich::markdown(&body, links)),
                }
            }
        }
        MessageBody::Image(_) => MessageSummary::Image,
        // App 不渲染文件消息；按不认识的消息类型一样显示，交给 Agent 是桥的事。
        MessageBody::File(_) => MessageSummary::Other {
            kind: "m.file".to_owned(),
        },
        MessageBody::Undecryptable => MessageSummary::Undecryptable,
        MessageBody::Redacted => MessageSummary::Redacted,
        MessageBody::Other { kind } => MessageSummary::Other { kind },
    }
}

/// 连不上时主人看到的话。连接的情况由 `HomeViewModel` 说，原文只进日志（ADR-0032）。
pub(crate) fn not_connected() -> String {
    l10n!(CATALOG, language(), "chat-not-connected")
}
