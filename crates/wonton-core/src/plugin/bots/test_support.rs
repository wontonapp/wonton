//! 测试用：直接写 Bot 记录。

use wonton_protocol::BotKeeper;

use super::super::manager::PluginManager;
use super::super::manifest::PluginId;
use super::store::{BotEntry, PluginBots};
use crate::matrix::BotAccount;

impl PluginManager {
    /// 测试用：直接写 Bot 记录（网关和总线的测试不装插件，只认令牌）。
    pub(crate) fn bot_records_for_test(
        &self,
        id: &PluginId,
        entries: &[(&str, &str, BotKeeper, &str)],
    ) {
        let bots = entries
            .iter()
            .map(|(bot, user_id, keeper, token)| {
                (
                    bot.to_string(),
                    BotEntry {
                        account: BotAccount {
                            user_id: user_id.to_string(),
                            home_room: format!("!{bot}:test"),
                        },
                        device_id: None,
                        keeper: keeper.clone(),
                        bus_token: token.to_string(),
                    },
                )
            })
            .collect();
        self.store.bots().save(id, &PluginBots { bots }).unwrap();
    }
}
