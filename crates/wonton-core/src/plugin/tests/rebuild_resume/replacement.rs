use super::*;

#[tokio::test]
async fn concurrent_start_and_watch_do_not_duplicate_a_replacement() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine.clone(), &dir));
    let installed = manager.install(&app(), &[], super::langs()).await.unwrap();
    docker.remove(APP);
    let held = docker.hold(&format!("POST /containers/{APP}/start"));
    let first = {
        let manager = Arc::clone(&manager);
        let id = installed.id.clone();
        tokio::spawn(async move { manager.start_detached(id).await })
    };
    if tokio::time::timeout(Duration::from_secs(5), held.reached())
        .await
        .is_err()
    {
        held.release();
        panic!("replacement never reached start: {:?}", first.await);
    }
    let second =
        tokio::time::timeout(Duration::from_secs(2), manager.start_detached(installed.id)).await;
    manager.watch_containers().await;
    held.release();
    let second = second.expect("concurrent start must reject a busy operation");
    assert!(matches!(
        second,
        Err(super::super::InstallError::Conflict(_))
    ));
    assert_eq!(first.await.unwrap().unwrap().status, PluginStatus::Running);
    assert_eq!(docker.containers(), [APP]);
    assert_eq!(docker.creations(APP), 2);
}
#[tokio::test]
async fn a_partial_replacement_redelivers_configs_and_completes_one_shots_before_serving() {
    let (docker, engine) = FakeDocker::start().await;
    let engine = engine
        .with_request_limit_for_test(Duration::from_secs(1))
        .with_slow_request_limit_for_test(Duration::from_secs(1));
    let dir = tempfile::tempdir().unwrap();
    let init = "wonton-app-test--init";
    docker.set_start_state(
        init,
        serde_json::json!({"Status": "exited", "Running": false, "ExitCode": 0}),
    );
    let source = format!(
        "configs:\n  seed:\n    content: 'rendered configuration'\n{}",
        package(
            "  init:\n    image: busybox\n    restart: 'no'\n  app:\n    image: nginx\n    environment: {TZ: '${TZ}'}\n    configs: [{source: seed, target: /etc/app.conf}]\n    depends_on: {init: {condition: service_completed_successfully}}",
            "  permissions: []",
        )
    );
    let manager = manager_with(engine.clone(), &dir);
    let installed = manager.install(&source, &[], super::langs()).await.unwrap();
    drop(manager);
    let manager = Arc::new(upgraded(engine, &dir));
    let held = docker.hold_committed_create(APP);
    let restored = manager.restore().await;
    held.release();
    restored.unwrap();
    assert!(matches!(
        manager.list()[0].status,
        PluginStatus::Degraded { .. }
    ));
    assert!(
        docker.archive(APP).is_none(),
        "timed-out create has not received configs yet"
    );
    assert_eq!(
        manager.start_detached(installed.id).await.unwrap().status,
        PluginStatus::Running
    );
    let uploaded = docker
        .archive(APP)
        .expect("recovery must deliver config to final container");
    let mut archive = tar::Archive::new(uploaded.as_slice());
    let entries: Vec<_> = archive
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().into_owned();
            let mut text = String::new();
            std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
            (path, text)
        })
        .collect();
    assert!(
        entries
            .iter()
            .any(|(path, text)| path.ends_with("app.conf") && text == "rendered configuration")
    );
    assert_eq!(docker.containers(), [APP, init]);
    assert!((2..=3).contains(&docker.creations(APP)));
    let writes = docker.writes();
    let init_started = writes
        .iter()
        .rposition(|call| call == &format!("POST /containers/{init}/start"))
        .unwrap();
    let app_started = writes
        .iter()
        .rposition(|call| call == &format!("POST /containers/{APP}/start"))
        .unwrap();
    assert!(init_started < app_started);
}
#[tokio::test]
async fn starting_journal_redelivers_configs_after_a_create_completed_before_delivery() {
    let (docker, engine) = FakeDocker::start().await;
    let engine = engine
        .with_request_limit_for_test(Duration::from_secs(1))
        .with_slow_request_limit_for_test(Duration::from_secs(1));
    let dir = tempfile::tempdir().unwrap();
    let source = format!(
        "configs:\n  seed:\n    content: 'must be delivered'\n{}",
        package(
            "  app:\n    image: nginx\n    configs: [{source: seed, target: /etc/app.conf}]",
            "  permissions: []",
        )
    );
    let manager = Arc::new(manager_with(engine.clone(), &dir));
    let installed = manager.install(&source, &[], super::langs()).await.unwrap();
    docker.remove(APP);
    let held = docker.hold_committed_create(APP);
    let result = manager.start_detached(installed.id.clone()).await;
    held.release();
    assert!(result.is_err());
    assert!(docker.archive(APP).is_none());
    let mut record = manager.store.load(&installed.id).unwrap().unwrap();
    record.lifecycle.recovery.as_mut().unwrap().stage = PluginRecoveryStage::Starting;
    manager.store.save(&record).unwrap();
    drop(manager);
    let restarted = manager_with(engine, &dir);
    restarted.restore().await.unwrap();
    retry_due(&restarted, &installed.id);
    restarted.watch_containers().await;
    assert_eq!(restarted.list()[0].status, PluginStatus::Running);
    assert!(
        docker.archive(APP).is_some(),
        "Starting journal cannot assume configs were delivered"
    );
    assert_eq!(docker.containers(), [APP]);
    assert!((2..=3).contains(&docker.creations(APP)));
}
