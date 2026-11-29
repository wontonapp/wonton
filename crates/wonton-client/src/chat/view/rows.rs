use std::collections::HashMap;

use wonton_matrix::{LatestMessage, Membership, MessageBody, RoomInfo, UserId};
use wonton_protocol::{
    BotChatAvailability, ChatLayout, MessageSummary, RoomBot, RoomMembership, RoomPreview, RoomRow,
};

use super::super::links::LinkTargets;
use super::text::summary;

/// `core`：核心账号，和它的私聊是通知房间。
/// 邀请在最前面，其余按最新消息排。还没有消息的放最后，按名字排：SDK 给的顺序在设备之间不一样，同一个账号两台设备要排得一样。
pub(crate) fn sort_rooms(rows: &mut [RoomRow]) {
    rows.sort_by(|a, b| {
        let invited = |row: &RoomRow| row.membership == RoomMembership::Invited;
        let latest = |row: &RoomRow| row.preview.as_ref().map(|preview| preview.timestamp_ms);
        invited(b)
            .cmp(&invited(a))
            .then_with(|| latest(b).cmp(&latest(a)))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.room_id.cmp(&b.room_id))
    });
}

/// `side_chats`：房间里有认得的 Bot 声明了支持旁聊（ADR-0093 §1）。
pub(crate) fn room_row(
    room: RoomInfo,
    core: &UserId,
    layout: ChatLayout,
    bots: &HashMap<String, BotChatAvailability>,
    bot: Option<RoomBot>,
    side_chats: bool,
) -> RoomRow {
    let is_read_only = room.direct_user_id.as_deref() == Some(core);
    let bot_chat = room
        .direct_user_id
        .as_ref()
        .and_then(|user| bots.get(user.as_str()).copied());
    RoomRow {
        unread_mentions: room.unread_mentions,
        layout,
        room_id: room.room_id.to_string(),
        name: room.name,
        is_direct: room.is_direct,
        direct_user_id: room.direct_user_id.map(|user| user.to_string()),
        plugin: None,
        bot_chat,
        bot,
        is_encrypted: room.is_encrypted,
        is_read_only,
        membership: match room.membership {
            Membership::Joined => RoomMembership::Joined,
            Membership::Invited => RoomMembership::Invited,
            Membership::Left | Membership::Knocked | Membership::Banned => RoomMembership::Left,
        },
        preview: room
            .latest
            .and_then(|latest| preview(latest, bots, side_chats)),
        side_chats,
        unread_count: room.unread_count,
        call_active: room.call_active,
    }
}

/// 预览。不是消息的事件（成员变化等）不做预览。旁聊的根、结果行和话题里的消息给旁聊的标题和状态
/// （ADR-0093 §4）；只看这一条定不了“没收到结果”，那要看话题里的情况，预览里按结果行或开着算。
fn preview(
    latest: LatestMessage,
    bots: &HashMap<String, BotChatAvailability>,
    side_chats: bool,
) -> Option<RoomPreview> {
    if matches!(&latest.body, MessageBody::Other { kind } if kind == "state") {
        return None;
    }
    if let Some(side_chat) = &latest.side_chat {
        let state =
            super::super::side_chat::card_state(side_chats, side_chat.result.as_ref(), None, 0);
        return Some(RoomPreview {
            sender_name: latest.sender_name,
            is_own: latest.is_own,
            body: MessageSummary::SideChat {
                title: side_chat.title.clone(),
                state,
            },
            timestamp_ms: latest.timestamp_ms,
        });
    }
    // Agent 的状态行不进预览（ADR-0082）：状态对象在 SDK 的最新消息里读不到，只能按“Bot 发的提示消息”认，
    // 显示不出上一条就先空着，答案到了预览跟着换。
    if matches!(&latest.body, MessageBody::Notice(_))
        && bots.contains_key(latest.sender_id.as_str())
    {
        return None;
    }
    let body = summary(latest.body, latest.is_own, &LinkTargets::default());
    Some(RoomPreview {
        sender_name: latest.sender_name,
        is_own: latest.is_own,
        body,
        timestamp_ms: latest.timestamp_ms,
    })
}
