//! 没有聊天页的插件、非 Bot 的普通安装都不占这一行。

use super::*;

#[test]
fn plugins_without_a_bot_and_other_states_stay_out() {
    let mut plain = plugin("app.photos", PluginState::Installing, None);
    plain.chat = None;
    let rows = run(
        vec![
            plain,
            plugin(
                "app.memos",
                PluginState::Running {
                    health: PluginHealth::Healthy,
                },
                None,
            ),
        ],
        &[],
        &[preview("app.memos", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn a_plain_agent_install_writes_no_chat_row() {
    let rows = run(
        Vec::new(),
        &[task("app.tool", PluginTaskState::Succeeded)],
        &[preview("app.tool", false)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert!(rows.is_empty());
}
