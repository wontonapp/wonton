//! 出口把菜单上的增量并进 update，判断要不要滚到底。

use std::sync::Arc;

use tokio::sync::{mpsc, watch};
use wonton_matrix::{OwnedRoomId, Vector};
use wonton_protocol::{
    BackPagination, ChatViewModel, MessageContent, TimelineContent, TimelineDiff, TimelineItem,
    TimelineViewport,
};

use super::super::rich;
use super::*;

fn text() -> MessageContent {
    MessageContent::Text {
        body: "hi".to_owned(),
        blocks: rich::plain("hi", &Default::default()),
        files: Vec::new(),
    }
}

fn empty_chat() -> (watch::Sender<ChatViewModel>, watch::Receiver<ChatViewModel>) {
    watch::channel(ChatViewModel {
        ask: None,
        account: wonton_protocol::ChatAccount::SignedOut,
        sync: wonton_protocol::ChatSync::Idle,
        encryption: wonton_protocol::EncryptionStatus {
            verification: wonton_protocol::DeviceVerification::Unknown,
            recovery: wonton_protocol::RecoveryStatus::Unknown,
            recovery_key: None,
            backup_reminder: None,
            can_verify_with_other_device: false,
            can_reset: false,
            recovery_next_step: wonton_protocol::RecoveryNextStep::None,
            verification_flow: None,
            key_handoff: None,
        },
        rooms: Vec::new(),
        shared_contacts: Vec::new(),
        installing_bots: Vec::new(),
        problem: None,
        push: wonton_protocol::PushStatus::NoEndpoint,
        pending_confirmations: Vec::new(),
        settled_confirmations: Vec::new(),
        background_notifications: Vec::new(),
        bots: Vec::new(),
        own_private_bot: None,
        own_private_bot_problem: None,
        chat_layout_default: Default::default(),
    })
}

#[test]
fn only_new_own_messages_interrupt_reading_history() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (_, room_view) = watch::channel(None);
    let (_, chat) = empty_chat();
    let (_, confirmations) = watch::channel(Arc::new(Vec::new()));
    let outbox = Outbox::new(
        tx,
        Arc::default(),
        room_view,
        chat,
        OwnedRoomId::try_from("!room:example.com").unwrap(),
        confirmations,
        crate::chat::jump::seeded(),
    );
    let item = |id: &str, own: bool| TimelineItem {
        id: id.to_owned(),
        content: TimelineContent::Message {
            message: wonton_protocol::TimelineMessage {
                mentions_me: false,
                unread_anchor: false,
                event_id: None,
                sender_id: "@owner:example.com".into(),
                sender_name: "Owner".into(),
                is_own: own,
                timestamp_ms: 0,
                send_state: wonton_protocol::SendState::Sent,
                body: text(),
                edited: false,
                read_by: Vec::new(),
                reply: None,
                side_chat: None,
                preview: None,
                actions: Vec::new(),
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
    let away = TimelineViewport::Away { new_messages: 3 };
    let send = |diff| {
        outbox
            .send(
                &Vector::new(),
                vec![diff],
                BackPagination::Idle,
                away,
                None,
                false,
                None,
                None,
            )
            .unwrap()
    };
    send(TimelineDiff::Reset {
        items: vec![item("history", true)],
    });
    assert!(!rx.try_recv().unwrap().scroll_to_bottom);
    send(TimelineDiff::PushBack {
        item: item("bot", false),
    });
    let update = rx.try_recv().unwrap();
    assert!(!update.scroll_to_bottom);
    assert_eq!(update.viewport, away);
    send(TimelineDiff::PushBack {
        item: item("own", true),
    });
    assert!(rx.try_recv().unwrap().scroll_to_bottom);
    send(TimelineDiff::Set {
        index: 2,
        item: item("own", true),
    });
    assert!(!rx.try_recv().unwrap().scroll_to_bottom);
    send(TimelineDiff::Set {
        index: 1,
        item: item("bot", false),
    });
    assert!(!rx.try_recv().unwrap().scroll_to_bottom);
    send(TimelineDiff::PushFront {
        item: item("older", true),
    });
    assert!(!rx.try_recv().unwrap().scroll_to_bottom);
}
