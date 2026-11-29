//! 推送和保持连接的后台通知共用的映射。

use serde_json::{Map, Value};
use wonton_l10n::l10n;
use wonton_matrix::{EventId, MessageBody, Notification, RoomId, UserId};
use wonton_protocol::{
    ChatFailure, NOTICE_FIELD, NotificationCategory, PluginNotice, PushContent, PushNotification,
};

use crate::chat::{LinkTargets, core_account, summary};
use crate::l10n::{CATALOG, language};

/// 推送和保持连接的后台通知共用的映射（ADR-0003 的“设计：保持连接”）：发送者、房间名、类别、
/// 取不到正文的占位。确认卡片的推送不在这里：它不是房间里的消息，见
/// [`PushLink::resolve_confirmation`](crate::push::PushLink::resolve_confirmation)。
pub(crate) fn push_notification(
    server_id: Option<String>,
    own_user: &UserId,
    room_id: &RoomId,
    event_id: &EventId,
    message: Notification,
) -> Option<PushNotification> {
    let notice = plugin_notice(own_user, &message.sender, &message.custom);
    // 点通知直接进旁聊（ADR-0093 §5）：话题里的消息按它的话题根。
    let thread_root = thread_of(&message.custom);
    let content = match message.body {
        MessageBody::Undecryptable => PushContent::Unavailable {
            reason: ChatFailure::NotReady,
            message: l10n!(CATALOG, language(), "push-room-key-missing"),
        },
        MessageBody::Other { kind } if kind == "m.room.member" => PushContent::Invite,
        body => PushContent::Message {
            summary: summary(body, false, &LinkTargets::default()),
        },
    };
    Some(PushNotification {
        server_id,
        room_id: room_id.to_string(),
        event_id: event_id.to_string(),
        sender: Some(message.sender_name),
        room_name: message.room_name,
        content,
        category: if notice.is_some() {
            NotificationCategory::PluginNotice
        } else {
            NotificationCategory::Message
        },
        confirmation: None,
        contact_request: None,
        thread_root,
        hidden: false,
        // 这两项构造时还不知道：保持连接那一路自己填，推送这一路由 [`PushLink::decorate`](crate::push::PushLink::decorate) 统一补。
        lock_screen_private: false,
        unread_total: 0,
    })
}

/// 话题里的消息的话题根（`m.relates_to` 的 `m.thread`）。
fn thread_of(custom: &Map<String, Value>) -> Option<String> {
    let relation = custom.get("m.relates_to")?;
    (relation.get("rel_type")?.as_str()? == "m.thread")
        .then(|| relation.get("event_id")?.as_str().map(str::to_owned))
        .flatten()
}

/// 核心账号发的、带插件通知字段且读得懂的消息（ADR-0047）。别人发的同样结构的内容当普通消息；比这个 App 新的核心
/// 写的、读不懂的也是：`body` 是写给其他客户端看的纯文本，主人看得到。
fn plugin_notice(
    own_user: &UserId,
    sender: &UserId,
    custom: &Map<String, Value>,
) -> Option<PluginNotice> {
    if sender != core_account(own_user) {
        return None;
    }
    serde_json::from_value(custom.get(NOTICE_FIELD)?.clone()).ok()
}

#[cfg(test)]
#[path = "summary_tests.rs"]
mod summary_tests;
