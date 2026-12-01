//! 聊天的行为测试：只经导出给原生壳的接口（`ClientCore`、`Action`、订阅）驱动，手机经隧道和本地代理登录主人
//! 的 Matrix 账号、和 Bot 聊天，重启后会话和加密都还在。
//!
//! `cargo test -p wonton-client --test it chat:: -- --include-ignored`（`scripts/check.sh` 有 Docker 时自动运行）。

mod agent_run;
mod ask_agent;
mod ask_target;
mod bot_profile;
pub mod bot_profile_support;
mod card_plugin_refresh;
mod choices;
mod common;
pub(crate) use common::*;
mod concurrent_timelines;
mod confirmation;
mod device_name;
mod draft;
mod edit_typing;
mod end_to_end;
mod file_link;
mod jumps;
mod key_handoff;
mod key_upload_order;
mod layout;
mod link_preview;
mod members;
mod mentions;
mod message_actions;
mod my_avatar;
mod notification_actions;
mod offline_start;
mod onboarding;
mod pending;
mod plugin_status;
mod push;
mod push_method;
mod rebuild_reason;
mod recovery;
mod refused;
mod relogin;
mod replies;
mod restart;
mod resume;
mod send;
mod sender_avatar;
mod server_switch;
mod side_chat;
mod stale_join;
mod subscriptions;
pub(crate) mod support;
mod sync_order;
mod timeline;
mod timeline_position;
mod upload_progress;
mod verification;
mod widget;
