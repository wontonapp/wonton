//! 文件协议的契约测试：编号和链接、正文拆分、消息拼装、线上格式、落盘写法、房间列表。
//!
//! 各行为分在子模块，共用夹具在 `common`。

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::*;
use crate::{Action, FileAction, RoomRow};

mod common;
mod extract;
mod ids;
mod message;
mod room_listing;
mod round_trip;
mod stored;
mod wire;
pub(super) use common::*;
