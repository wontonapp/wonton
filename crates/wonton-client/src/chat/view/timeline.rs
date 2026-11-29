use wonton_matrix::{EntryKind, Message, MessageBody, TimelineEntry, VectorDiff};
use wonton_protocol::{
    MediaHandle, QuotedMessage, TimelineContent, TimelineDiff, TimelineItem, TimelineMessage,
};

use super::super::agent_run::BotsView;
use super::super::links::LinkTargets;
use super::super::menu::message_actions;
use super::super::previews;
use super::super::read_mark::{EntryMark, ReadMark};
use super::super::reply::{quoted_content, reply_quote};
use super::message::message_content;
use super::state::{own_status, send_state};
use crate::l10n::language;

pub(crate) fn timeline_item(
    entry: TimelineEntry,
    read: &ReadMark,
    links: &LinkTargets,
    bots: &BotsView,
    previews: &previews::Previews,
) -> TimelineItem {
    let mark = read.of_entry(&entry.id);
    let content = match entry.kind {
        EntryKind::Message(message) => match &message.agent_run {
            // 只有核心认得的 Bot 发的状态对象才是 AgentRun，别人发的按普通消息显示（ADR-0082 第 4 节）。
            Some(status) if bots.is_bot(message.sender.as_str()) => {
                let body = match &message.body {
                    MessageBody::Text(text) | MessageBody::Notice(text) => text.clone(),
                    _ => String::new(),
                };
                bots.content(
                    status,
                    &body,
                    message.sender.as_str(),
                    &message.sender_name,
                    message.timestamp_ms,
                )
            }
            // 旁聊的结果行和带标记的根（ADR-0093 §4）。
            _ => match bots.side_chats().content(&message) {
                Some(content) => content,
                None => TimelineContent::Message {
                    message: timeline_message(*message, mark, links, previews, bots),
                },
            },
        },
        EntryKind::Notice(text) => TimelineContent::Notice { text },
        EntryKind::ProfileChange {
            user_id,
            name,
            previous_name,
            avatar_changed,
        } => TimelineContent::ProfileChange {
            user_id: user_id.to_string(),
            name,
            previous_name,
            avatar_changed,
        },
        EntryKind::DateDivider(timestamp_ms) => TimelineContent::DateDivider { timestamp_ms },
        EntryKind::ReadMarker => TimelineContent::ReadMarker,
        EntryKind::TimelineStart => TimelineContent::TimelineStart,
    };
    TimelineItem {
        id: entry.id,
        content,
    }
}

fn timeline_message(
    message: Message,
    mark: EntryMark,
    links: &LinkTargets,
    previews: &previews::Previews,
    bots: &BotsView,
) -> TimelineMessage {
    let side_chat = bots.side_chats().card_of(&message);
    let choices = super::super::choices::choices(&message, language());
    let sender_avatar = message.sender_avatar.as_deref().and_then(avatar_handle);
    // 卡片不再是时间线里的消息（ADR-0016）：旧的核心发的卡片和别的消息一样按正文显示，这里没有特殊处理。
    // 预览只给文字消息：事件里带的直接用，没有的用核心取回的缓存（还在取的下一批带上）。
    let preview = previews::message_preview(&message, links, previews);
    let body = message_content(message.body, message.is_own, links);
    let event_id = message.event_id.map(|id| id.to_string());
    let sender_id = message.sender.to_string();
    let actions = message_actions(
        &body,
        event_id.as_deref(),
        message.can_redact,
        message.is_own,
        |event_id| QuotedMessage {
            event_id,
            sender_id: sender_id.clone(),
            sender_name: message.sender_name.clone(),
            content: quoted_content(&body),
        },
    );
    let send_state = send_state(message.status);
    TimelineMessage {
        mentions_me: message.mentions_me,
        unread_anchor: false,
        event_id,
        sender_id,
        sender_name: message.sender_name,
        is_own: message.is_own,
        timestamp_ms: message.timestamp_ms,
        edited: message.edited,
        reply: message.reply.map(|reply| reply_quote(reply, links)),
        side_chat,
        preview,
        actions,
        body,
        status: own_status(message.is_own, &send_state, mark.read),
        send_state,
        read_by: mark.readers,
        group: message.group,
        receipt: mark.receipt,
        starts_time_group: mark.starts_time_group,
        run: wonton_protocol::MessageRun::Alone,
        choices,
        sender_avatar,
    }
}

/// 发送者头像的句柄；地址无效时记一条 warning，界面按没有头像画。
fn avatar_handle(url: &str) -> Option<MediaHandle> {
    match wonton_matrix::media_token(url) {
        Ok(token) => Some(MediaHandle { token }),
        Err(error) => {
            tracing::warn!(%error, "Invalid sender avatar MXC");
            None
        }
    }
}

/// 下标超出 `u32` 的时间线不存在（几十亿条），真遇到就截到最大值。
fn index(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

pub(crate) fn timeline_diff(
    diff: VectorDiff<TimelineEntry>,
    read: &ReadMark,
    links: &LinkTargets,
    bots: &BotsView,
    previews: &previews::Previews,
) -> TimelineDiff {
    let item = |entry| timeline_item(entry, read, links, bots, previews);
    match diff {
        VectorDiff::Append { values } => TimelineDiff::Append {
            items: values.into_iter().map(item).collect(),
        },
        VectorDiff::Clear => TimelineDiff::Clear,
        VectorDiff::PushFront { value } => TimelineDiff::PushFront { item: item(value) },
        VectorDiff::PushBack { value } => TimelineDiff::PushBack { item: item(value) },
        VectorDiff::PopFront => TimelineDiff::PopFront,
        VectorDiff::PopBack => TimelineDiff::PopBack,
        VectorDiff::Insert { index: at, value } => TimelineDiff::Insert {
            index: index(at),
            item: item(value),
        },
        VectorDiff::Set { index: at, value } => TimelineDiff::Set {
            index: index(at),
            item: item(value),
        },
        VectorDiff::Remove { index: at } => TimelineDiff::Remove { index: index(at) },
        VectorDiff::Truncate { length } => TimelineDiff::Truncate {
            length: index(length),
        },
        VectorDiff::Reset { values } => TimelineDiff::Reset {
            items: values.into_iter().map(item).collect(),
        },
    }
}
