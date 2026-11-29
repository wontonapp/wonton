//! 补全的节奏：安装和启动各探测一次，健康巡检只读列表，核心重启后也只补一次。

use super::*;

#[tokio::test]
async fn healthy_rounds_only_read_the_catalog() {
    let state = Arc::new(Mutex::new(RouteReply {
        listed: true,
        ..RouteReply::default()
    }));
    let bed = bed_with_route(state.clone()).await;
    bed.install_consumer().await;
    // 刚安装的那一次补全；之后多轮健康巡检只读列表。
    assert_eq!(state.lock().unwrap().completions, 1);
    assert!(bed.hints().await.is_empty());
    let catalogs = state.lock().unwrap().catalogs;
    let now = Instant::now();
    for round in 1..=12 {
        bed.manager
            .watch_models_at(
                vec![Bed::consumer_id()],
                false,
                now + Duration::from_secs(round * 30),
            )
            .await;
    }
    assert_eq!(state.lock().unwrap().completions, 1, "健康稳态不发补全");
    assert_eq!(state.lock().unwrap().catalogs, catalogs + 12);
    bed.assert_running();
}

#[tokio::test]
async fn starting_a_consumer_probes_once_but_an_idempotent_start_does_not() {
    let state = Arc::new(Mutex::new(RouteReply {
        listed: true,
        ..RouteReply::default()
    }));
    let bed = bed_with_route(state.clone()).await;
    bed.install_consumer().await;
    let manager = Arc::new(bed.manager);
    let id = Bed::consumer_id();
    assert_eq!(state.lock().unwrap().completions, 1);
    manager.start_detached(id.clone()).await.unwrap();
    assert_eq!(state.lock().unwrap().completions, 1, "已经在跑就不重发");

    // 容器停了再启动：算“刚启动”，补全一次；之后的巡检不再发。
    let container = container_name("app-test", "web");
    bed.docker.set_state(
        &container,
        json!({"Status": "exited", "Running": false, "ExitCode": 0}),
    );
    manager.watch_containers().await;
    assert!(matches!(
        manager.status_of(&id),
        Some(PluginStatus::Degraded { .. })
    ));
    bed.docker.set_start_state(
        &container,
        json!({"Status": "running", "Running": true, "Health": {"Status": "healthy"}}),
    );
    manager.start_detached(id.clone()).await.unwrap();
    assert_eq!(state.lock().unwrap().completions, 2);
    manager.watch_containers().await;
    assert_eq!(state.lock().unwrap().completions, 2);
}

#[tokio::test]
async fn a_restarted_core_probes_once_then_uses_only_catalogs() {
    let state = Arc::new(Mutex::new(RouteReply {
        listed: true,
        ..RouteReply::default()
    }));
    let bed = bed_with_route(state.clone()).await;
    bed.install_consumer().await;
    assert_eq!(state.lock().unwrap().completions, 1);
    let restarted = manager_with(bed.engine.clone(), &bed._dir);
    restarted.restore().await.unwrap();
    // 核心启动首轮：补全一次；之后的巡检只读列表。
    restarted.watch_containers().await;
    assert_eq!(state.lock().unwrap().completions, 2);
    restarted.watch_containers().await;
    assert_eq!(state.lock().unwrap().completions, 2);
}
