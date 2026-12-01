//! 房间生命周期与本人 Bot 的作用域：打开时间线、换会话和换服务器的代际交接、前台重发取数、
//! Outbox 的通话状态。
//!
//! 各行为分在同名子模块，共用的聊天链路、会话夹具和受控核心放在 `common`。

#[path = "room_lifecycle_tests/common.rs"]
mod common;

#[path = "room_lifecycle_tests/own_bot_read.rs"]
mod own_bot_read;

#[path = "room_lifecycle_tests/outbox.rs"]
mod outbox;

#[path = "room_lifecycle_tests/scope_handoff.rs"]
mod scope_handoff;

#[path = "room_lifecycle_tests/timeline_open.rs"]
mod timeline_open;
