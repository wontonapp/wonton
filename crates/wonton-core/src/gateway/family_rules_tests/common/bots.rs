//! 测试里的两个 Bot 注册。

use super::*;

/// 两个插件各有一个 Bot、带 `matrix.bot` 权限：`hermes` 归主人，`claw` 归 `other_keeper`。
pub(in crate::gateway) fn register_bots(plugins: &PluginManager, other_keeper: BotKeeper) {
    let owner = BotKeeper::User {
        username: "owner".to_owned(),
    };
    for (plugin, network, user, token, keeper) in [
        (
            "app.echo",
            "172.30.1.0/24",
            "@hermes:test",
            BOT_TOKEN,
            owner,
        ),
        (
            "app.other",
            "172.30.2.0/24",
            "@claw:test",
            OTHER_TOKEN,
            other_keeper,
        ),
    ] {
        plugins.register_source_for_test(
            plugin,
            network,
            vec!["matrix.bot".parse::<Permission>().unwrap()],
        );
        plugins.bot_records_for_test(
            &PluginId::parse(plugin).unwrap(),
            &[("default", user, keeper, token)],
        );
    }
}
