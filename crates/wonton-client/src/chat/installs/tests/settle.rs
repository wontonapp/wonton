//! 装好以后等私聊，等不到就撤行；新一轮尝试重新计时。

use super::*;

#[test]
fn after_success_it_waits_for_the_chat_then_gives_up() {
    let now = Instant::now();
    let mut settling = HashMap::new();
    let tasks = [task("app.hermes", PluginTaskState::Succeeded)];
    let previews = [preview("app.hermes", true)];
    let rows = run(Vec::new(), &tasks, &previews, &[], &mut settling, now);
    assert!(matches!(
        &rows[0].state,
        BotInstallState::Running { progress } if progress.stage == InstallStage::WaitingForBot
    ));

    let later = now + SETTLE + Duration::from_secs(1);
    let rows = run(Vec::new(), &tasks, &previews, &[], &mut settling, later);
    assert!(rows.is_empty(), "等太久了就不再占这一行");
}

#[test]
fn a_new_attempt_restarts_the_wait_for_the_chat() {
    let now = Instant::now();
    let mut settling = HashMap::new();
    settling.insert(
        "app.hermes".to_owned(),
        now - SETTLE - Duration::from_secs(5),
    );
    let rows = run(
        Vec::new(),
        &[task("app.hermes", PluginTaskState::Running)],
        &[preview("app.hermes", true)],
        &[],
        &mut settling,
        now,
    );
    assert_eq!(rows.len(), 1, "新一轮在装");
    assert!(!settling.contains_key("app.hermes"), "旧的成功时刻作废");
}
