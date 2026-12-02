//! 正在装的 Bot 插件按阶段出那一行；普通插件和其他状态的插件不出。

use super::*;

#[test]
fn an_installing_bot_plugin_gets_its_stage_row() {
    let mut installing = plugin("app.hermes", PluginState::Installing, None);
    installing.install_progress = progress(InstallStage::PullingImages);
    let rows = run(
        vec![installing],
        &[],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "标题 app.hermes");
    assert_eq!(rows[0].operation, PluginOperation::Install);
    assert_eq!(
        rows[0].source.as_deref(),
        Some("github:owner/app.hermes@v1.0.0")
    );
    assert!(matches!(
        &rows[0].state,
        BotInstallState::Running { progress }
            if progress.stage == InstallStage::PullingImages && progress.percent == Some(40)
    ));
}
