//! 转发文字和图片照原样到达目标房间，不是回复、加密图片不重新上传；转发到没加入的房间、回复别的房间里的消息按输入非法
//! 拒绝。

use super::*;

/// 转发文字和图片：目标房间里是同样的内容、不是回复，加密图片不重新上传、对方照样取得到。转发到没加入的房间、
/// 回复别的房间里的消息都按输入非法拒绝。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn forwarded_messages_arrive_as_they_were() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    phone.connect(&home);
    phone.signed_in().await;
    let bot = home.bot("hermes", "Hermes").await;
    let direct = accept_the_bots_encrypted_invite(&home, &phone, &bot).await;
    let group = join_group_room(&phone, &bot, "Group").await;
    let bot_direct = bot.open_room(&direct).await.expect("Bot 打开私聊");
    bot_direct
        .send_text("转发这句", &[])
        .await
        .expect("Bot 发文字");
    bot_direct
        .send_image(super::test_image(), None)
        .await
        .expect("Bot 发图片");
    let mut timeline = Timeline::open(&phone, direct.as_str()).await;
    let (text_item, text) = timeline
        .until("收到要转发的文字", |item| {
            text_message(item, "转发这句")
        })
        .await;
    let (image_item, original) = timeline
        .until("收到要转发的图片", |item| match &item.content {
            TimelineContent::Message { message } => match &message.body {
                MessageContent::Image { image } => Some((item.id.clone(), image.clone())),
                _ => None,
            },
            _ => None,
        })
        .await;
    assert!(text.actions.contains(&MessageAction::Forward));

    let forward = |item_id: &str, to: &str, comment: Option<&str>| Action::Timeline {
        action: TimelineAction::ForwardMessage {
            target: TimelineTarget {
                room_id: direct.to_string(),
                thread_root: None,
            },
            item_id: item_id.to_owned(),
            to_room_id: to.to_owned(),
            comment: comment.map(str::to_owned),
        },
    };
    let nowhere = phone.dispatch(forward(&text_item, "!nowhere:wonton.localhost", None));
    assert!(
        matches!(nowhere, Err(CoreError::InvalidInput { .. })),
        "{nowhere:?}"
    );
    phone
        .dispatch(forward(&text_item, group.as_str(), None))
        .unwrap();
    phone
        .dispatch(forward(&image_item, group.as_str(), None))
        .unwrap();

    let bot_group = bot.open_room(&group).await.expect("Bot 打开群聊");
    bot_receives(&bot_group, "群里收到转发的文字", |m| {
        (m.sender.as_str() == OWNER && m.body == MessageBody::Text("转发这句".to_owned()))
            .then(|| assert!(m.reply.is_none(), "转发的不是回复"))
    })
    .await;
    let forwarded = bot_receives(&bot_group, "群里收到转发的图片", |m| {
        match &m.body {
            MessageBody::Image(image) if m.sender.as_str() == OWNER => {
                assert!(m.reply.is_none(), "转发的不是回复");
                Some(image.clone())
            }
            _ => None,
        }
    })
    .await;
    assert_eq!(
        forwarded.media_token(),
        original.media.token,
        "没有重新上传"
    );
    let bytes = bot
        .download_media(&forwarded.media_token())
        .await
        .expect("Bot 取图片");
    assert_eq!(bytes, PNG);

    reply_to_another_room_is_invalid(&phone, group.as_str(), text.event_id.unwrap()).await;
}
