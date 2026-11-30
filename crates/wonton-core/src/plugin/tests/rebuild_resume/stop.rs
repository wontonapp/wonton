use super::*;

#[tokio::test]
async fn explicit_stop_survives_restart_and_drift_until_manual_start() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine.clone(), &dir));
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    assert_eq!(
        manager.lifecycle_status(&installed.id).unwrap().desired,
        PluginDesiredState::Running
    );
    assert_eq!(
        manager
            .stop_detached(installed.id.clone())
            .await
            .unwrap()
            .status,
        PluginStatus::Stopped
    );
    assert_eq!(
        manager
            .stop_detached(installed.id.clone())
            .await
            .unwrap()
            .status,
        PluginStatus::Stopped
    );
    drop(manager);
    let restarted = Arc::new(upgraded(engine, &dir));
    let before = docker.writes();
    restarted.restore().await.unwrap();
    restarted.watch_containers().await;
    let lifecycle = restarted.lifecycle_status(&installed.id).unwrap();
    assert_eq!(lifecycle.desired, PluginDesiredState::Stopped);
    assert_eq!(lifecycle.recovery, None);
    assert_eq!(restarted.list()[0].status, PluginStatus::Stopped);
    assert_eq!(
        docker.writes(),
        before,
        "restore/watch must not rebuild or start an explicit stop"
    );
    assert_eq!(
        restarted
            .start_detached(installed.id.clone())
            .await
            .unwrap()
            .status,
        PluginStatus::Running
    );
    let lifecycle = restarted.lifecycle_status(&installed.id).unwrap();
    assert_eq!(lifecycle.desired, PluginDesiredState::Running);
    assert_eq!(lifecycle.recovery, None);
    assert_eq!(docker.containers(), [APP]);
    assert_eq!(docker.creations(APP), 2);
}
#[tokio::test]
async fn failed_explicit_stop_keeps_stopped_intent_and_never_queues_start() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine.clone(), &dir));
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    docker.fail_stops(Some("injected stop failure"));
    assert!(manager.stop_detached(installed.id.clone()).await.is_err());
    let lifecycle = manager.lifecycle_status(&installed.id).unwrap();
    assert_eq!(lifecycle.desired, PluginDesiredState::Stopped);
    let recovery = lifecycle.recovery.as_ref().unwrap();
    assert_eq!(recovery.stage, PluginRecoveryStage::Stopping);
    assert_eq!(recovery.category, "docker_rejected");
    assert!(recovery.reason.contains("injected stop failure"));
    assert_eq!(recovery.next_retry_at, None);
    drop(manager);
    docker.fail_stops(None);
    docker.set_state(
        APP,
        serde_json::json!({"Status": "exited", "Running": false, "ExitCode": 0}),
    );
    let restarted = Arc::new(upgraded(engine, &dir));
    let writes = docker.writes();
    restarted.restore().await.unwrap();
    restarted.watch_containers().await;
    assert_eq!(
        docker.writes(),
        writes,
        "failed owner stop must never become an automatic start"
    );
    assert_eq!(
        restarted.lifecycle_status(&installed.id).unwrap().desired,
        PluginDesiredState::Stopped
    );
    assert_eq!(docker.creations(APP), 1);
}
#[tokio::test]
async fn stale_metadata_cannot_erase_stop_intent_or_retry_budget() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine, &dir));
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    let mut stale = manager.store.load(&installed.id).unwrap().unwrap();
    manager.stop_detached(installed.id.clone()).await.unwrap();
    stale.ask_every_update = true;
    manager.store.save_metadata(&stale).unwrap();
    let saved = manager.store.load(&installed.id).unwrap().unwrap();
    assert!(saved.ask_every_update);
    assert_eq!(saved.lifecycle.desired, PluginDesiredState::Stopped);
    assert_eq!(saved.lifecycle.recovery, None);
    manager.watch_containers().await;
    assert_eq!(manager.list()[0].status, PluginStatus::Stopped);
}
