//! 长按菜单测试共用的夹具：建群、邀请和加入、等房间状态、认消息和菜单、升权限、构造转发动作。

use super::*;

/// Bot 建一个不加密的群聊、邀请主人，主人加入。主人在里面是普通成员（power level 0）。
pub(crate) async fn join_group_room(phone: &Phone, bot: &MatrixSession, name: &str) -> OwnedRoomId {
    let room_id = invite_to_group_room(phone, bot, name).await;
    join(phone, &room_id).await;
    room_id
}

/// Bot 建一个不加密的群聊、邀请主人，等主人收到邀请。历史对新加入的成员可见（`private_chat` 预设）。
pub(crate) async fn invite_to_group_room(
    phone: &Phone,
    bot: &MatrixSession,
    name: &str,
) -> OwnedRoomId {
    let owner: OwnedUserId = OWNER.parse().unwrap();
    let room_id = bot
        .create_group_room(name, &owner)
        .await
        .expect("Bot 建群聊");
    phone
        .wait_chat(
            "收到群聊的邀请",
            membership(&room_id, RoomMembership::Invited),
        )
        .await;
    room_id
}

pub(crate) async fn join(phone: &Phone, room_id: &OwnedRoomId) {
    phone.wait_ready().await;
    phone
        .dispatch(Action::Chat {
            action: wonton_protocol::ChatAction::JoinRoom {
                room_id: room_id.to_string(),
            },
        })
        .unwrap();
    phone
        .wait_chat("加入群聊", membership(room_id, RoomMembership::Joined))
        .await;
}

fn membership(
    room_id: &OwnedRoomId,
    wanted: RoomMembership,
) -> impl FnMut(&wonton_client::ChatViewModel) -> Option<()> {
    let room_id = room_id.clone();
    move |view| {
        view.rooms
            .iter()
            .any(|row| row.room_id == room_id.as_str() && row.membership == wanted)
            .then_some(())
    }
}

/// 正文是 `body` 的文字消息：条目 ID 和消息。
pub(crate) fn text_message(item: &TimelineItem, body: &str) -> Option<(String, TimelineMessage)> {
    match &item.content {
        TimelineContent::Message { message } if matches!(&message.body, MessageContent::Text { body: text, .. } if text == body) => {
            Some((item.id.clone(), message.clone()))
        }
        _ => None,
    }
}

/// 事件 ID 是 `event_id` 的消息。
pub(crate) fn by_event(item: &TimelineItem, event_id: &str) -> Option<TimelineMessage> {
    match &item.content {
        TimelineContent::Message { message } if message.event_id.as_deref() == Some(event_id) => {
            Some(message.clone())
        }
        _ => None,
    }
}

/// 菜单项的种类，按菜单顺序。
pub(crate) fn kinds(actions: &[MessageAction]) -> Vec<&'static str> {
    actions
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

/// 把 `user` 在房间里的权限升到 100（管理员）。
pub(crate) async fn promote(room: &ChatRoom, user: &str) {
    let mut levels = room
        .fetch_state_event_content("m.room.power_levels", "")
        .await
        .expect("取权限")
        .expect("房间有权限事件");
    levels["users"][user] = 100.into();
    room.send_state_event_raw("m.room.power_levels", "", levels)
        .await
        .expect("改权限");
}

/// 服务器拒收的一条停在本地回显：没有事件 ID，菜单只有复制。取消它，后面的才发得出去。
pub(crate) async fn rejected_echo_only_copies(phone: &Phone, timeline: &mut Timeline, room: &str) {
    // 事件远超 65535 字节，Tuwunel 拒收（413 M_TOO_LARGE）。
    let too_long = "字".repeat(30_000);
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::SendText {
                target: TimelineTarget {
                    room_id: room.to_owned(),
                    thread_root: None,
                },
                body: too_long.clone(),
                reply_to: None,
                mentions: vec![],
            },
        })
        .unwrap();
    let (item_id, rejected) = timeline
        .until("太长的那条被拒收", |item| {
            text_message(item, &too_long)
                .filter(|(_, m)| matches!(m.send_state, SendState::Failed { .. }))
        })
        .await;
    assert_eq!(rejected.event_id, None);
    assert_eq!(kinds(&rejected.actions), ["copy"]);
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::CancelSend {
                target: TimelineTarget {
                    room_id: room.to_owned(),
                    thread_root: None,
                },
                item_id,
            },
        })
        .unwrap();
}

/// 转发 `item` 到 `to`，带一条 `comment`。
pub(crate) fn forward_to(
    from: &OwnedRoomId,
    item: &str,
    to: &OwnedRoomId,
    comment: Option<&str>,
) -> Action {
    Action::Timeline {
        action: TimelineAction::ForwardMessage {
            target: TimelineTarget {
                room_id: from.to_string(),
                thread_root: None,
            },
            item_id: item.to_owned(),
            to_room_id: to.to_string(),
            comment: comment.map(str::to_owned),
        },
    }
}

/// 房间里的文字内容。
pub(crate) fn own_texts(messages: &[Message]) -> Vec<String> {
    messages
        .iter()
        .filter(|message| message.sender.as_str() == OWNER)
        .filter_map(|message| match &message.body {
            MessageBody::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// 回复的消息不在这个房间里：发不出去，按输入非法进 `problem`。
pub(crate) async fn reply_to_another_room_is_invalid(phone: &Phone, room: &str, elsewhere: String) {
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::SendText {
                target: TimelineTarget {
                    room_id: room.to_owned(),
                    thread_root: None,
                },
                body: "引用别的房间".to_owned(),
                reply_to: Some(elsewhere),
                mentions: vec![],
            },
        })
        .unwrap();
    phone
        .wait_chat("回复别的房间的消息被拒", |view| {
            view.problem
                .as_ref()
                .filter(|problem| problem.reason == ChatFailure::InvalidInput)
                .map(drop)
        })
        .await;
}
