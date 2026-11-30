use super::*;

#[tokio::test]
async fn a_committed_create_really_times_out_and_leaves_one_created_resource() {
    let (docker, engine) = FakeDocker::start().await;
    let engine = engine
        .with_request_limit_for_test(Duration::from_secs(1))
        .with_slow_request_limit_for_test(Duration::from_secs(1));
    let hold = docker.hold_committed_create(APP);
    let result = engine
        .create_container(APP, ContainerCreateBody::default())
        .await;
    hold.release();
    let error = result.unwrap_err();
    assert!(matches!(error, EngineError::TimedOut(_)), "{error}");
    assert_eq!(docker.containers(), [APP]);
    assert_eq!(docker.creations(APP), 1);
    let state = engine
        .inspect_container(APP)
        .await
        .unwrap()
        .unwrap()
        .state
        .unwrap();
    assert_eq!(state.status.unwrap().to_string(), "created");
    assert_eq!(state.running, Some(false));
    engine.start_container(APP).await.unwrap();
    assert_eq!(
        engine
            .inspect_container(APP)
            .await
            .unwrap()
            .unwrap()
            .state
            .unwrap()
            .running,
        Some(true)
    );
}
#[tokio::test]
async fn fake_stop_is_observable_and_start_preserves_configured_health() {
    let (docker, engine) = FakeDocker::start().await;
    docker.add_container(APP, "app.test");
    let unhealthy = serde_json::json!({"Status": "running", "Running": true, "Health": {"Status": "unhealthy"}});
    docker.set_state(APP, unhealthy);
    engine.stop_container(APP).await.unwrap();
    let stopped = engine
        .inspect_container(APP)
        .await
        .unwrap()
        .unwrap()
        .state
        .unwrap();
    assert_eq!(stopped.running, Some(false));
    engine.start_container(APP).await.unwrap();
    let started = engine
        .inspect_container(APP)
        .await
        .unwrap()
        .unwrap()
        .state
        .unwrap();
    assert_eq!(started.running, Some(true));
    assert_eq!(
        started.health.unwrap().status.unwrap().to_string(),
        "unhealthy"
    );
}
#[tokio::test]
async fn committed_create_fault_is_named_one_shot_and_isolated_per_fake() {
    let (faulty, engine) = FakeDocker::start().await;
    let (other, other_engine) = FakeDocker::start().await;
    let engine = engine
        .with_request_limit_for_test(Duration::from_secs(1))
        .with_slow_request_limit_for_test(Duration::from_secs(1));
    let hold = faulty.hold_committed_create(APP);
    other_engine
        .create_container(APP, ContainerCreateBody::default())
        .await
        .unwrap();
    engine
        .create_container("unrelated", ContainerCreateBody::default())
        .await
        .unwrap();
    let timed_out = engine
        .create_container(APP, ContainerCreateBody::default())
        .await;
    hold.release();
    assert!(matches!(timed_out, Err(EngineError::TimedOut(_))));
    assert_eq!(other.containers(), [APP]);
    engine.remove_container(APP).await.unwrap();
    engine
        .create_container(APP, ContainerCreateBody::default())
        .await
        .unwrap();
    assert_eq!(
        faulty.creations(APP),
        2,
        "fault must only affect one matching request"
    );
}
