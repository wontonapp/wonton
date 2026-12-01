//! 移除能力 Bot：先给受影响的连接挑选替代提供方，断开并撤销旧连接，再恢复使用方。
//!
//! 挑选替代在 `plan`，断开在 `forget`，撤销在 `revoke`，恢复使用方在 `recover`；这里只留对外类型。

mod forget;
mod plan;
mod recover;
mod revoke;

use std::collections::BTreeMap;

use super::{Connection, Manifest};

pub(in crate::plugin) struct BotRemovalRecovery(Vec<ConsumerRecovery>);

struct ConsumerRecovery {
    consumer: String,
    bot: Option<String>,
    manifest: Manifest,
    vars: BTreeMap<String, String>,
    was_connected: bool,
}

pub(in crate::plugin) struct BotRemovalReplacements(Vec<BotRemovalReplacement>);

struct BotRemovalReplacement {
    connection: Connection,
    borrowed_plugin_connection: bool,
}
