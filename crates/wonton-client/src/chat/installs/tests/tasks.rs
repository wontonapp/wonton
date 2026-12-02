//! 插件列表里还没有的插件，只要有运行中的任务也照样出一行。

use super::*;

#[test]
fn a_running_task_without_the_plugin_listed_still_shows() {
    let rows = run(
        Vec::new(),
        &[task("app.hermes", PluginTaskState::Running)],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1);
    assert!(matches!(
        &rows[0].state,
        BotInstallState::Running { progress } if progress.stage == InstallStage::Other
    ));
}
