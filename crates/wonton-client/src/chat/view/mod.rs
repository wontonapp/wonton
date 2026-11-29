//! 把 `wonton-matrix` 的结果转成 ViewModel：房间行、时间线条目和增量、加密状态、按原因分类的错误。
//!
//! 门面：对外只留这些入口，按职责分在下面的模块里——房间行与预览、时间线与增量、消息正文、未读与
//! 解密入口、发送与设备状态、摘要与提示文本、错误分类。

mod errors;
mod message;
mod rows;
mod state;
mod text;
mod timeline;
mod unread;

#[cfg(test)]
pub(crate) use errors::core_failure;
pub(crate) use errors::{core_error, failure};
pub(super) use message::message_content;
pub(crate) use rows::{room_row, sort_rooms};
pub(crate) use state::{recovery, verification};
pub(crate) use text::{not_connected, summary};
pub(crate) use timeline::{timeline_diff, timeline_item};
pub(crate) use unread::{key_notice, unread_total};

#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
