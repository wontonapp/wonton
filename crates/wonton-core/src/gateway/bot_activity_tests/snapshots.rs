//! 快照的内容：健康、停止会改运行状态和版本，只列有 Bot 记录的清单。

use super::*;

#[tokio::test]
async fn plugin_health_and_stopping_change_running_and_revision() {
    let h = Home::start(Duration::from_secs(60)).await;
    let initial = h.report(None).await;
    assert!(initial.bots[0].running);
    for state in [
        json!({"Status": "running", "Running": true, "Health": {"Status": "starting"}}),
        json!({"Status": "exited", "Running": false, "ExitCode": 0}),
        json!({"Status": "running", "Running": true, "Health": {"Status": "unhealthy"}}),
    ] {
        let before = h.report(None).await;
        h.docker.set_state("wonton-app-activity--bot", state);
        h.gateway.plugins.restore().await.unwrap();
        let snapshot = h.report(Some(before.rev)).await;
        assert!(!snapshot.bots[0].running);
        assert!(snapshot.rev > before.rev);
    }
}

#[tokio::test]
async fn snapshots_only_include_bot_manifests_with_records() {
    let h = Home::start(Duration::from_secs(60)).await;
    let missing = PluginPackage::parse(&BOT.replace("app.activity", "app.missing"), &langs())
        .unwrap()
        .manifest;
    h.gateway
        .plugins
        .register_for_test(missing, PluginStatus::Running, None);
    let plain = PluginPackage::parse(
        &BOT.replace("app.activity", "app.plain")
            .replace("[matrix.bot, tools]", "[]"),
        &langs(),
    )
    .unwrap()
    .manifest;
    h.gateway
        .plugins
        .register_for_test(plain, PluginStatus::Running, None);
    let snapshot = h.report(None).await;
    assert_eq!(
        snapshot
            .bots
            .iter()
            .map(|bot| bot.plugin_id.as_str())
            .collect::<Vec<_>>(),
        ["app.activity"]
    );
}
