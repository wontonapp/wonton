use super::*;
use wonton_protocol::{ChatLayout, RoomMembership, RoomRow};

fn room(unread_count: u64, membership: RoomMembership) -> RoomRow {
    RoomRow {
        unread_mentions: 0,
        room_id: "!room:example.org".into(),
        name: String::new(),
        is_direct: false,
        direct_user_id: None,
        plugin: None,
        bot_chat: None,
        bot: None,
        is_encrypted: true,
        is_read_only: false,
        membership,
        preview: None,
        side_chats: false,
        unread_count,
        layout: ChatLayout::default(),
        call_active: false,
    }
}

#[tokio::test]
async fn unread_subscription_uses_rooms_saturates_and_delivers_zero() {
    let dir = tempfile::tempdir().unwrap();
    let core = crate::ClientCore::new(dir.path().to_string_lossy().into_owned()).unwrap();
    let sender = watch::Sender::new(core.chat());
    let subscription = UnreadSubscription::new(sender.subscribe());
    assert_eq!(subscription.next().await, Some(0));
    sender.send_modify(|view| {
        view.rooms = vec![
            room(4, RoomMembership::Joined),
            room(u64::MAX, RoomMembership::Invited),
        ]
    });
    assert_eq!(subscription.next().await, Some(5));
    sender.send_modify(|view| {
        view.rooms = vec![
            room(u64::MAX, RoomMembership::Joined),
            room(u64::MAX, RoomMembership::Joined),
        ]
    });
    assert_eq!(subscription.next().await, Some(u32::MAX));
    sender.send_modify(|view| view.rooms.clear());
    assert_eq!(subscription.next().await, Some(0));
    subscription.cancel();
    assert_eq!(subscription.next().await, None);
}
