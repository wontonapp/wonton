use super::*;

#[tokio::test]
async fn failed_recovery_backs_off_persists_budget_and_exhausts_after_five_attempts() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine.clone(), &dir));
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    engine.stop_container(APP).await.unwrap();
    docker.fail_starts(Some("injected restart failure"));
    let initial_before = now();
    assert!(manager.start_detached(installed.id.clone()).await.is_err());
    let initial_after = now();
    let initial = manager
        .lifecycle_status(&installed.id)
        .unwrap()
        .recovery
        .unwrap();
    assert_eq!(initial.category, "docker_rejected");
    assert!(initial.reason.contains("injected restart failure"));
    assert_eq!(initial.stage, PluginRecoveryStage::Starting);
    assert_eq!(initial.attempts, 0);
    assert!((initial_before + 30..=initial_after + 30).contains(&initial.next_retry_at.unwrap()));
    let writes = docker.writes();
    manager.watch_containers().await;
    assert_eq!(docker.writes(), writes, "not due: no mutating Docker calls");
    for (attempt, delay) in [
        (1, Some(60)),
        (2, Some(120)),
        (3, Some(240)),
        (4, Some(300)),
        (5, None),
    ] {
        retry_due(&manager, &installed.id);
        let before = now();
        manager.watch_containers().await;
        let after = now();
        let recovery = manager
            .lifecycle_status(&installed.id)
            .unwrap()
            .recovery
            .unwrap();
        assert_eq!(recovery.attempts, attempt);
        assert_eq!(recovery.category, "docker_rejected");
        assert!(recovery.reason.contains("injected restart failure"));
        match delay {
            Some(delay) => {
                assert!((before + delay..=after + delay).contains(&recovery.next_retry_at.unwrap()))
            }
            None => assert_eq!(recovery.next_retry_at, None),
        }
        let writes = docker.writes();
        manager.watch_containers().await;
        assert_eq!(docker.writes(), writes, "same deadline must not run twice");
    }
    let exhausted = manager.lifecycle_status(&installed.id).unwrap();
    drop(manager);
    let restarted = Arc::new(manager_with(engine, &dir));
    let writes = docker.writes();
    restarted.restore().await.unwrap();
    restarted.watch_containers().await;
    assert_eq!(
        restarted.lifecycle_status(&installed.id).unwrap(),
        exhausted
    );
    assert_eq!(
        docker.writes(),
        writes,
        "restart must not reset exhausted budget"
    );
    let PluginStatus::Degraded { reason } = restarted.list()[0].status.clone() else {
        panic!("failed recovery must stay visible")
    };
    assert!(reason.contains("injected restart failure"));
    docker.fail_starts(None);
    assert_eq!(
        restarted
            .start_detached(installed.id.clone())
            .await
            .unwrap()
            .status,
        PluginStatus::Running
    );
    assert_eq!(
        restarted.lifecycle_status(&installed.id).unwrap().recovery,
        None
    );
}
