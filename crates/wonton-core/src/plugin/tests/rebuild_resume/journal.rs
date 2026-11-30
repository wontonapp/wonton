use super::*;

#[tokio::test]
async fn an_interrupted_journal_with_missing_containers_resumes_but_legacy_stop_does_not() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine.clone(), &dir);
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    let mut record = manager.store.load(&installed.id).unwrap().unwrap();
    record.lifecycle.recovery = Some(PluginRecovery {
        category: "interrupted".into(),
        reason: "process stopped during replacement".into(),
        stage: PluginRecoveryStage::Replacing,
        attempts: 2,
        next_retry_at: None,
    });
    manager.store.save(&record).unwrap();
    docker.remove(APP);
    drop(manager);
    let restarted = manager_with(engine.clone(), &dir);
    restarted.restore().await.unwrap();
    let lifecycle = restarted.lifecycle_status(&installed.id).unwrap();
    assert_eq!(lifecycle.recovery.as_ref().unwrap().attempts, 2);
    retry_due(&restarted, &installed.id);
    restarted.watch_containers().await;
    assert_eq!(restarted.list()[0].status, PluginStatus::Running);
    assert_eq!(docker.containers(), [APP]);
    let mut record = restarted.store.load(&installed.id).unwrap().unwrap();
    record.lifecycle = Default::default();
    restarted.store.save(&record).unwrap();
    engine.stop_container(APP).await.unwrap();
    drop(restarted);
    let legacy = manager_with(engine, &dir);
    let writes = docker.writes();
    legacy.restore().await.unwrap();
    legacy.watch_containers().await;
    assert_eq!(legacy.list()[0].status, PluginStatus::Stopped);
    assert_eq!(
        legacy.lifecycle_status(&installed.id).unwrap().desired,
        PluginDesiredState::Unspecified
    );
    assert_eq!(docker.writes(), writes);
}
