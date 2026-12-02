//! 私聊出现后安装行让位；升级在私聊还在时保留自己的行。

use super::*;

#[test]
fn the_bot_chat_replaces_the_install_row() {
    let rows = run(
        vec![plugin(
            "app.hermes",
            PluginState::Running {
                health: PluginHealth::Healthy,
            },
            Some("@hermes:home"),
        )],
        &[task("app.hermes", PluginTaskState::Succeeded)],
        &[preview("app.hermes", true)],
        &[room("@hermes:home")],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert!(rows.is_empty(), "私聊出现了就不留安装行");

    let mut installing = plugin("app.hermes", PluginState::Installing, Some("@hermes:home"));
    installing.install_progress = progress(InstallStage::Starting);
    let rows = run(
        vec![installing],
        &[],
        &[preview("app.hermes", true)],
        &[room("@hermes:home")],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert!(rows.is_empty(), "Bot 已经建好、私聊已在，安装行让位");
}

#[test]
fn an_upgrade_keeps_its_row_while_the_chat_exists() {
    let mut upgrading = plugin("app.hermes", PluginState::Upgrading, Some("@hermes:home"));
    upgrading.install_progress = progress(InstallStage::Starting);
    let rows = run(
        vec![upgrading],
        &[],
        &[preview("app.hermes", true)],
        &[room("@hermes:home")],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].operation, PluginOperation::Upgrade);
}
