use wonton_matrix::MessageBody;
use wonton_protocol::{
    FileAttachment, FileLinks, ImageCaption, ImageContent, MediaHandle, MessageContent, RichBlock,
    extract_file_links,
};

use super::super::links::LinkTargets;
use super::super::rich;
pub(crate) fn message_content(
    body: MessageBody,
    is_own: bool,
    links: &LinkTargets,
) -> MessageContent {
    match body {
        MessageBody::Text(text) | MessageBody::Notice(text) => {
            let FileLinks { body, files } = extract_file_links(&text);
            let blocks = blocks_of(&body, is_own, links);
            MessageContent::Text {
                body,
                blocks,
                files,
            }
        }
        MessageBody::Image(image) => MessageContent::Image {
            image: ImageContent {
                media: MediaHandle {
                    token: image.media_token(),
                },
                thumbnail: image.thumbnail_token().map(|token| MediaHandle { token }),
                filename: image.filename,
                mime_type: image.mime_type,
                size: image.size,
                width: image.width,
                height: image.height,
                caption: image.caption.map(|body| ImageCaption {
                    blocks: blocks_of(&body, is_own, links),
                    body,
                }),
            },
        },
        MessageBody::Undecryptable => MessageContent::Undecryptable,
        MessageBody::Redacted => MessageContent::Redacted,
        MessageBody::File(file) => MessageContent::File {
            file: FileAttachment {
                media: MediaHandle {
                    token: file.media_token(),
                },
                filename: file.filename,
                mime_type: file.mime_type,
                size: file.size,
                caption: file.caption.map(|body| ImageCaption {
                    blocks: blocks_of(&body, is_own, links),
                    body,
                }),
            },
        },
        MessageBody::Other { kind } => MessageContent::Unsupported { kind },
    }
}

fn blocks_of(body: &str, is_own: bool, links: &LinkTargets) -> Vec<RichBlock> {
    if is_own {
        rich::plain(body, links)
    } else {
        rich::markdown(body, links)
    }
}
