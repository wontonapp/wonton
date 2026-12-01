//! 任务状态里有疑问时的线格式。

use serde_json::json;

use super::*;

#[test]
fn an_uncertain_task_keeps_its_wire_format() {
    assert_eq!(
        serde_json::to_value(PluginTaskState::Uncertain {
            message: "x".to_owned(),
            next_step: PluginTaskNextStep::CheckInstalled,
        })
        .unwrap(),
        json!({"type": "uncertain", "message": "x", "next_step": "check_installed"})
    );
}
