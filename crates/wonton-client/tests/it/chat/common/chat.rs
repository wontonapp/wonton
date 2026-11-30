//! 和 Bot 收发文字和图片。

use wonton_client::{Action, ImageThumbnail, ImageUpload, MessageContent, TimelineContent};
use wonton_matrix::{MatrixSession, MessageBody, OwnedRoomId};
use wonton_protocol::{TimelineAction, TimelineTarget};

use super::super::support::{Phone, Timeline};
use super::{PNG, THUMBNAIL, bot_receives, bots_image, sender, test_image};

/// 收发文字和图片：时间线按增量更新，图片凭句柄取到原图。
pub(crate) async fn chat_with_the_bot(phone: &Phone, bot: &MatrixSession, room_id: &OwnedRoomId) {
    phone.wait_ready().await;
    let bot_room = bot.open_room(room_id).await.expect("Bot 打开私聊");
    bot_room
        .send_text("你好，主人", &[])
        .await
        .expect("Bot 发文字");
    let mut timeline = Timeline::open(phone, room_id.as_str()).await;
    timeline
        .until(
            "收到 Bot 的文字，发送者显示 Bot 的名字",
            |item| sender(item, "你好，主人").filter(|name| name == "Hermes"),
        )
        .await;

    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::SendText {
                target: TimelineTarget {
                    room_id: room_id.to_string(),
                    thread_root: None,
                },
                body: "  你好，Hermes  ".to_owned(),
                reply_to: None,
                mentions: vec![],
            },
        })
        .unwrap();
    bot_receives(&bot_room, "Bot 收到主人的文字", |message| {
        (message.body == MessageBody::Text("你好，Hermes".to_owned())).then_some(())
    })
    .await;

    bot_room
        .send_image(test_image(), None)
        .await
        .expect("Bot 发图片");
    let image = timeline.until("收到 Bot 的图片", bots_image).await;
    let bytes = phone.load_media(image.media).await.expect("取图片");
    assert_eq!(bytes, PNG, "取到的图片和原图不一致");
    let thumbnail = image.thumbnail.expect("Bot 的图片带缩略图");
    let bytes = phone.load_media(thumbnail).await.expect("取缩略图");
    assert_eq!(bytes, THUMBNAIL, "取到的缩略图和发送的不一致");

    // 主人发图片：核心上传原图和壳生成的缩略图，时间线里出现自己的图片，Bot 收到的也带缩略图。
    phone
        .dispatch(Action::Timeline {
            action: TimelineAction::SendImage {
                caption: None,
                target: TimelineTarget {
                    room_id: room_id.to_string(),
                    thread_root: None,
                },
                image: ImageUpload {
                    filename: "reply.png".to_owned(),
                    mime_type: "image/png".to_owned(),
                    data: PNG.to_vec(),
                    width: Some(2),
                    height: Some(2),
                    thumbnail: Some(ImageThumbnail {
                        mime_type: "image/png".to_owned(),
                        data: THUMBNAIL.to_vec(),
                        width: 1,
                        height: 1,
                    }),
                },
                reply_to: None,
            },
        })
        .unwrap();
    timeline
        .until("自己的图片已发出", |item| match &item.content {
            TimelineContent::Message { message }
                if message.is_own
                    && message.event_id.is_some()
                    && matches!(&message.body, MessageContent::Image { image } if image.filename == "reply.png") =>
            {
                Some(())
            }
            _ => None,
        })
        .await;
    let received = bot_receives(&bot_room, "Bot 收到主人的图片", |message| match &message
        .body
    {
        MessageBody::Image(image) if image.filename == "reply.png" => image.thumbnail_token(),
        _ => None,
    })
    .await;
    let bytes = bot.download_media(&received).await.expect("Bot 取缩略图");
    assert_eq!(bytes, THUMBNAIL, "Bot 取到的缩略图和主人发的不一致");
}
