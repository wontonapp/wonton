//! Outbox 出站更新。

use super::common::*;

/// Outbox 把通话状态原样带进 update（房间那边由集成用例 `call_active_follows_the_room` 覆盖）。
#[tokio::test]
async fn outbox_forwards_call_active() {
    let (chat, _dir) = rig();
    let room: OwnedRoomId = "!room:example.com".parse().unwrap();
    let (sender, mut updates) = mpsc::unbounded_channel();
    let room_view = watch::channel(None).1;
    let outbox = Outbox::new(
        sender,
        Arc::default(),
        room_view,
        chat.view.subscribe(),
        room,
        watch::Sender::new(Arc::new(Vec::new())).subscribe(),
        crate::chat::jump::seeded(),
    );
    outbox
        .send(
            &Vector::new(),
            Vec::new(),
            BackPagination::Idle,
            TimelineViewport::Bottom,
            None,
            true,
            None,
            None,
        )
        .unwrap();
    assert!(updates.try_recv().unwrap().call_active);
}
