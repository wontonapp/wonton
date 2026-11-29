//! 输入框的附件区和一起发送（ADR-0094）。
//!
//! 附件放进附件区就开始上传。点发送后，字、回复对象和附件变成一条待发消息；这一条的附件全部传完、文件授权给房间后，
//! 由这个房间的发送任务（[`sender`]）把一组事件按顺序交给 matrix-sdk 的发送队列。同一房间的待发消息按点发送的顺序交出。

mod attachment;
mod direct;
mod link;
mod mention;
mod send;
mod sender;
mod state;
mod store;
pub(crate) mod uplink;
mod validate;
mod worker;

pub(crate) use direct::NewItem;
pub(crate) use link::ComposerLink;

#[cfg(test)]
mod tests;
