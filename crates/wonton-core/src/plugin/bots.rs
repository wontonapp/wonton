//! 插件的 Bot（`matrix.bot`，插件规范的“Matrix Bot”）：安装时代 Bot 登录一台设备、设置资料、建好主房间，
//! 注入 `WONTON_MATRIX_*`，插件装好后把主房间交给归属人；卸载时吊销 Bot 的设备，删除数据时停用账号。
//!
//! 记录在插件记录目录下的 `bots/<插件 id>.json`：每个 Bot 一条（[`PluginBots`]），记 Matrix 身份、这次登录的
//! 设备、归属人（[`wonton_protocol::BotKeeper`]）和总线令牌。不删数据卸载、安装失败回滚都保留，重装时沿用，房间和历史都还在。
//! 只有删除数据时才停用账号、删掉记录。建别的 Bot、删 Bot 的部署在 [`super::bots_lifecycle`]。

pub(super) use self::access::is_bot;
pub use self::store::{BotEntry, BotStore, PluginBots};
pub use self::text::check_bot_name;

mod access;
mod error;
mod handover;
mod lookup;
mod provision;
mod retire;
mod status;
mod store;
mod text;

#[cfg(test)]
mod test_support;
