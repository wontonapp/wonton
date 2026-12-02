//! 失败还原成可重试的一行，并盖过更早的任务快照；重试和再次失败各有去处。

use super::*;

#[test]
fn server_failure_restores_a_retryable_row_without_local_task_or_preview() {
    let failed = failed_record();
    let expected_source = failed.source.clone();
    let rows = run(
        vec![failed],
        &[],
        &[],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, expected_source);
    assert_eq!(rows[0].operation, PluginOperation::Install);
    assert_eq!(
        rows[0].state,
        BotInstallState::Failed {
            reason: PluginFailure::SourceUnavailable,
            message: "pull failed; cleanup failed".into(),
        }
    );
}

#[test]
fn server_failure_overrides_stale_uncertain_and_successful_tasks() {
    for state in [
        PluginTaskState::Uncertain {
            message: "connection lost".into(),
            next_step: wonton_protocol::PluginTaskNextStep::CheckInstalled,
        },
        PluginTaskState::Succeeded,
    ] {
        let mut settling = HashMap::from([("app.hermes".into(), Instant::now())]);
        let rows = run(
            vec![failed_record()],
            &[task("app.hermes", state)],
            &[preview("app.hermes", true)],
            &[],
            &mut settling,
            Instant::now(),
        );
        assert_eq!(rows.len(), 1);
        assert!(matches!(
            rows[0].state,
            BotInstallState::Failed {
                reason: PluginFailure::SourceUnavailable,
                ..
            }
        ));
        assert_eq!(
            rows[0].source.as_deref(),
            Some("github:owner/hermes@v1.0.0")
        );
        assert!(settling.is_empty());
    }
}

#[test]
fn successful_retry_is_not_reclassified_by_the_previous_failure_snapshot() {
    let mut view = wonton_protocol::PluginsViewModel {
        installed: Some(installed(vec![failed_record()])),
        tasks: vec![task("app.hermes", PluginTaskState::Succeeded)],
        ..Default::default()
    };
    PluginsLink::derive(&mut view);
    assert_eq!(view.tasks[0].state, PluginTaskState::Succeeded);
    assert!(view.updatable.is_empty());
    assert!(!PluginsLink::derive(&mut view));
}

#[test]
fn active_retry_supersedes_the_cached_failure_row() {
    let rows = run(
        vec![failed_record()],
        &[task("app.hermes", PluginTaskState::Running)],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1);
    assert!(matches!(rows[0].state, BotInstallState::Running { .. }));
    assert_eq!(rows[0].source, preview("app.hermes", true).source);
}

#[test]
fn a_failed_install_shows_its_category_and_retry_source() {
    let rows = run(
        Vec::new(),
        &[task(
            "app.hermes",
            PluginTaskState::Failed {
                reason: PluginFailure::TransportUnavailable,
                message: "连不上".into(),
            },
        )],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(
        rows[0].state,
        BotInstallState::Failed {
            reason: PluginFailure::TransportUnavailable,
            message: "连不上".into(),
        }
    );
    assert_eq!(
        rows[0].source.as_deref(),
        Some("github:owner/app.hermes@v1.0.0")
    );

    let rows = run(
        Vec::new(),
        &[task(
            "app.hermes",
            PluginTaskState::Uncertain {
                message: "不知道".into(),
                next_step: wonton_protocol::PluginTaskNextStep::CheckInstalled,
            },
        )],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(
        rows[0].state,
        BotInstallState::Uncertain {
            message: "不知道".into(),
        }
    );
}

#[test]
fn a_failure_replaces_the_stale_installing_row() {
    let mut installing = plugin("app.hermes", PluginState::Installing, None);
    installing.install_progress = progress(InstallStage::Starting);
    let rows = run(
        vec![installing],
        &[task(
            "app.hermes",
            PluginTaskState::Failed {
                reason: PluginFailure::Upstream,
                message: "Docker 报错".into(),
            },
        )],
        &[preview("app.hermes", true)],
        &[],
        &mut HashMap::new(),
        Instant::now(),
    );
    assert_eq!(rows.len(), 1, "几秒前的“正在装”不能和失败并排");
    assert!(matches!(rows[0].state, BotInstallState::Failed { .. }));
}
