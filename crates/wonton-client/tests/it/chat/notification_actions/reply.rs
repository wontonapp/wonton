//! 通知里直接回消息：先落待发队列，不碰输入框草稿和附件，重启后仍按顺序发出。

use super::*;

/// 通知回复先持久化到待发队列，不拿输入框的草稿和附件；重启后仍按顺序发出。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_reply_typed_in_the_notification_reaches_the_room() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let room_id = accept_the_bots_invite(&home, &phone, &bot).await;
    let bot_room = bot.open_room(&room_id).await.expect("Bot 打开私聊");
    bot_room
        .send_text("你的快递到了", &[])
        .await
        .expect("Bot 发送");
    let original_id = bot_receives(&bot_room, "原消息有服务器 ID", |message| {
        (message.body == MessageBody::Text("你的快递到了".into()))
            .then(|| message.event_id.clone())
            .flatten()
    })
    .await;
    let target = TimelineTarget {
        room_id: room_id.to_string(),
        thread_root: None,
    };
    home.pause_uploads();
    let tray_id = prepare_notification_composer(&phone, &target).await;
    drop(phone);
    let phone = Phone::open(dir.path());
    // 通知动作自己等待冷启动恢复；成功仅表示进入持久化队列，不要求服务器已收到。
    phone
        .reply_to_push(
            Some("1".into()),
            target.room_id.clone(),
            None,
            Some(original_id.to_string()),
            " 现在就下来 ".into(),
        )
        .await
        .expect("回复进入待发队列");
    let pending = notification_composer(&phone, &target, 2).await;
    assert_notification_pending(&pending, &tray_id);
    assert_notification_draft(&phone, &target).await;
    assert_notification_rejections(&phone, &target, original_id.as_ref()).await;
    let after_rejection = notification_composer(&phone, &target, 2).await;
    assert_eq!(
        after_rejection
            .outgoing
            .iter()
            .map(|message| &message.id)
            .collect::<Vec<_>>(),
        pending
            .outgoing
            .iter()
            .map(|message| &message.id)
            .collect::<Vec<_>>()
    );

    // 回复尚未交给 Matrix 时再重启：ID、正文、无附件和附件区都从持久化状态恢复。
    drop(phone);
    let phone = Phone::open(dir.path());
    let restored = notification_composer(&phone, &target, 2).await;
    assert_notification_pending(&restored, &tray_id);
    for (before, after) in pending.outgoing.iter().zip(&restored.outgoing) {
        assert_eq!(before.id, after.id);
        assert_eq!(before.body, after.body);
        assert_eq!(
            before
                .attachments
                .iter()
                .map(|item| &item.id)
                .collect::<Vec<_>>(),
            after
                .attachments
                .iter()
                .map(|item| &item.id)
                .collect::<Vec<_>>()
        );
    }
    phone.signed_in().await;
    assert_notification_draft(&phone, &target).await;
    home.resume_uploads();
    let reply = bot_receives(&bot_room, "Bot 收到持久化通知回复", |message| {
        (message.body == MessageBody::Text("现在就下来".into())).then(|| message.clone())
    })
    .await;
    assert_eq!(
        reply.reply.map(|reply| reply.event_id),
        Some(original_id.clone())
    );
    assert!(reply.thread_root.is_none());
    notification_composer(&phone, &target, 0).await;
    assert_thread_notification_reply(&phone, &target, &original_id, &bot_room).await;
    let final_view = notification_composer(&phone, &target, 0).await;
    assert_eq!(final_view.attachments.len(), 1);
    assert_eq!(final_view.attachments[0].id, tray_id);
    assert_notification_draft(&phone, &target).await;
}
