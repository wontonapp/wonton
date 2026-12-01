//! 各行为子模块共用：入口清单、假插件后端、带真实网关的 Home 和单地址夹具。

pub(super) use super::apps::*;
pub(super) use super::backend::*;
pub(super) use super::gateway::*;
pub(super) use super::home::*;
pub(super) use super::race::*;
pub(super) use super::single::*;

pub(super) fn entry_public() -> [(&'static str, &'static str); 1] {
    [("x-wonton-entry", "public")]
}

pub(super) fn entry_lan() -> [(&'static str, &'static str); 1] {
    [("x-wonton-entry", "lan")]
}
