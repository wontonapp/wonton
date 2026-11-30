//! 确认卡片发给谁、谁发起、显示在哪个会话（ADR-0016 第 2 步、ADR-0045 的“卡片发给归属人”）。
//!
//! 私人 Bot 的普通卡片发给归属人，共享 Bot 和没有 Bot 的插件发给主人。装卸按归属人的角色：能装时问本人，
//! 要管理员批时问创建卡片时的全部管理员。来源会话只认发起的 Bot 和收件人都已加入的房间。

mod access;
mod admin;
mod dispatch;
mod levels;
mod origin;
mod subject;

pub(super) use origin::{checked, localpart, reported_origin};
pub(crate) use subject::Subject;
