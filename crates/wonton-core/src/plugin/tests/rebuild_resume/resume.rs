use super::*;

#[tokio::test]
async fn a_committed_create_timeout_during_drift_recovers_after_restart_without_losing_data() {
    let (docker, engine) = FakeDocker::start().await;
    let engine = engine
        .with_request_limit_for_test(Duration::from_secs(1))
        .with_slow_request_limit_for_test(Duration::from_secs(1));
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine.clone(), &dir);
    manager.install(&app(), &[], super::langs()).await.unwrap();
    let kept = dir.path().join("apps/app-test/data/keep.txt");
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, "persistent application data").unwrap();
    drop(manager);

    let manager = upgraded(engine.clone(), &dir);
    let hold = docker.hold_committed_create(APP);
    let restored = manager.restore().await;
    hold.release();
    restored.unwrap();
    assert!(matches!(
        manager.list()[0].status,
        PluginStatus::Degraded { .. }
    ));
    let id = manager.list()[0].id.clone();
    let lifecycle = manager.lifecycle_status(&id).unwrap();
    assert_eq!(lifecycle.desired, PluginDesiredState::Running);
    let recovery = lifecycle.recovery.unwrap();
    assert_eq!(recovery.category, "docker_timed_out");
    assert!(!recovery.reason.is_empty());
    assert_eq!(recovery.stage, PluginRecoveryStage::Replacing);
    assert_eq!(recovery.attempts, 0);
    assert!(recovery.next_retry_at.is_some());
    assert_eq!(
        docker
            .env(APP)
            .iter()
            .find(|env| env.starts_with("TZ="))
            .map(String::as_str),
        Some("TZ=Asia/Shanghai")
    );
    assert_eq!(docker.containers(), [APP]);
    assert_eq!(docker.creations(APP), 2);
    assert_eq!(
        engine
            .inspect_container(APP)
            .await
            .unwrap()
            .unwrap()
            .state
            .unwrap()
            .running,
        Some(false)
    );
    drop(manager);

    let restarted = Arc::new(upgraded(engine.clone(), &dir));
    restarted.restore().await.unwrap();
    let id = restarted.list()[0].id.clone();
    retry_due(&restarted, &id);
    restarted.watch_containers().await;
    assert_eq!(restarted.list()[0].status, PluginStatus::Running);
    assert_eq!(docker.containers(), [APP]);
    assert!(
        (2..=3).contains(&docker.creations(APP)),
        "at most one safe replacement"
    );
    assert_eq!(docker.volumes(), [VOLUME]);
    assert_eq!(
        std::fs::read_to_string(kept).unwrap(),
        "persistent application data"
    );
}
#[tokio::test]
async fn a_missing_container_start_can_resume_a_committed_create_timeout() {
    let (docker, engine) = FakeDocker::start().await;
    let engine = engine
        .with_request_limit_for_test(Duration::from_secs(1))
        .with_slow_request_limit_for_test(Duration::from_secs(1));
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine, &dir));
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    docker.remove(APP);
    let held = docker.hold_committed_create(APP);
    let first = manager.start_detached(installed.id.clone()).await;
    held.release();
    assert!(matches!(
        first,
        Err(super::super::InstallError::DockerTimedOut(_))
    ));
    assert_eq!(docker.containers(), [APP]);
    assert_eq!(
        manager.start_detached(installed.id).await.unwrap().status,
        PluginStatus::Running
    );
    assert_eq!(docker.containers(), [APP]);
    assert!((2..=3).contains(&docker.creations(APP)));
}
