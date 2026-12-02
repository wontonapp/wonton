//! 已安装列表和任务同时指向一个插件时只留一行。

use super::*;

#[test]
fn one_row_per_plugin_even_with_a_running_task() {
    let mut installing = plugin("app.hermes", PluginState::Installing, None);
    installing.install_progress = progress(InstallStage::PullingImages);
    let rows = run(
        vec![installing],
        &[task("app.hermes", PluginTaskState::Running)],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1);
    assert!(matches!(
        &rows[0].state,
        BotInstallState::Running { progress } if progress.stage == InstallStage::PullingImages
    ));
}
