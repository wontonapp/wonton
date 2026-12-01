//! 各行为子模块共用的夹具：图片、Bot 时间线的等待和断言。

use wonton_client::{ImageContent, MessageContent, TimelineContent, TimelineItem};
use wonton_matrix::testkit::eventually;
use wonton_matrix::{ChatRoom, Message};

mod chat;
pub(crate) use chat::*;
mod invite;
pub(crate) use invite::*;
mod recovery;
pub(crate) use recovery::*;

/// 2×2 的 PNG。
pub(crate) const PNG: &[u8] =
    include_bytes!("../../../../wonton-matrix/tests/tuwunel/fixtures/2x2.png");
/// 当缩略图用的字节。媒体的内容对 Matrix 不透明，测试只比对取回的字节。
pub(crate) const THUMBNAIL: &[u8] = b"a smaller preview of the PNG";

/// 等 Bot 的时间线里出现满足条件的消息。
pub(crate) async fn bot_receives<R>(
    room: &ChatRoom,
    what: &str,
    mut check: impl FnMut(&Message) -> Option<R>,
) -> R {
    eventually(what, room.message_updates().await, |messages| {
        messages.iter().find_map(&mut check)
    })
    .await
}

/// Bot 发的图片。加密房间里服务器做不了缩略图，图片都由发送端带上缩略图。
pub(crate) fn test_image() -> wonton_matrix::ImageUpload {
    wonton_matrix::ImageUpload {
        filename: "dot.png".to_owned(),
        mime_type: "image/png".to_owned(),
        data: PNG.to_vec(),
        width: Some(2),
        height: Some(2),
        thumbnail: Some(wonton_matrix::ImageThumbnail {
            mime_type: "image/png".to_owned(),
            data: THUMBNAIL.to_vec(),
            width: 1,
            height: 1,
        }),
    }
}

pub(crate) fn text(item: &TimelineItem, expected: &str) -> Option<()> {
    match &item.content {
        TimelineContent::Message { message } => {
            matches!(&message.body, MessageContent::Text { body, .. } if body == expected)
                .then_some(())
        }
        _ => None,
    }
}

/// 正文是 `expected` 的文字消息的发送者显示名。
fn sender(item: &TimelineItem, expected: &str) -> Option<String> {
    match &item.content {
        TimelineContent::Message { message } => {
            text(item, expected).map(|()| message.sender_name.clone())
        }
        _ => None,
    }
}

pub(crate) fn bots_image(item: &TimelineItem) -> Option<ImageContent> {
    match &item.content {
        TimelineContent::Message { message } if !message.is_own => match &message.body {
            MessageContent::Image { image } => Some(image.clone()),
            _ => None,
        },
        _ => None,
    }
}
