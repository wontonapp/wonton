//! 长按消息的菜单（ADR-0073）：菜单项按发送状态和本账号的权限给；撤回对双方都生效，没权限的当场拒绝；转发照原样
//! 发到另一个房间。
//!
//! 各行为分在子模块，共用夹具在 `common`。

use wonton_client::{
    Action, ChatFailure, CoreError, MessageContent, RoomMembership, SendState, TimelineContent,
    TimelineItem, TimelineMessage,
};
use wonton_matrix::testkit::eventually;
use wonton_matrix::{ChatRoom, MatrixSession, Message, MessageBody, OwnedRoomId, OwnedUserId};
use wonton_protocol::MessageAction;
use wonton_protocol::{TimelineAction, TimelineTarget};

use super::support::{Home, OWNER, Phone, Timeline};
use super::{
    PNG, accept_the_bots_encrypted_invite, accept_the_bots_invite, bot_receives, test_image,
};

mod common;
pub(super) use common::*;
mod comment;
mod forwarding;
mod menu;
