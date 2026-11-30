//! 长按消息的菜单（ADR-0073 第 1 节）：按消息给菜单项，并记下壳那边每条消息现在的菜单。
//!
//! 转发、撤回只认菜单里有的：核心按发给壳的那份时间线判断，和壳看到的一致，不另算一遍。所以时间线订阅每发一批增量，
//! 也照样应用到这里的一份菜单上（[`Outbox`]）。
//!
//! 门面：对外只留类型和按菜单找消息的入口，按职责分在下面的模块里——给菜单项、壳那边菜单的镜像、发增量的出口。

mod actions;
#[cfg(test)]
#[path = "menu/actions_tests.rs"]
mod actions_tests;
mod entries;
#[cfg(test)]
#[path = "menu/entries_tests.rs"]
mod entries_tests;
mod link;
mod outbox;
#[cfg(test)]
#[path = "menu/outbox_tests.rs"]
mod outbox_tests;

pub(in crate::chat) use actions::message_actions;
pub(crate) use entries::Menus;
pub(in crate::chat) use outbox::Outbox;
