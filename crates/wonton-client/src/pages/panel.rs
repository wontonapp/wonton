//! 聊天页面板(ADR-0052):页面列表在账号数据里,动作、校验和房间面板的读写都在这儿。
//!
//! 面板分主面板(全局账号数据 `app.wonton.layout`)和每个房间的面板(房间账号数据
//! `app.wonton.room_panel`)。最多 5 页;能放插件页、插件里的某一页和公网网页(只收 https)。
//! 错误给类别,文字在客户端的 .ftl。
use super::*;

mod list;
mod pin;
mod room;
mod selection;

#[cfg(test)]
#[path = "panel_writeback_tests.rs"]
mod panel_writeback_tests;
