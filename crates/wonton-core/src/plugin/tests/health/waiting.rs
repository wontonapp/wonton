//! 判定健康失败之后继续等：恢复的不提前判死，到期限仍是 unhealthy 的按没就绪报出来。

use super::*;

// 健康检查判成失败不等于没救：慢主机上的数据库冷启动会先探针全失败再恢复，安装要继续等，
// 不能一看到 unhealthy 就回滚（盲测 immich-db-start-timeout，核心 84f4092a3）。
#[tokio::test]
async fn an_unhealthy_container_that_recovers_is_not_failed_early() {
    let (docker, engine) = FakeDocker::start().await;
    let engine = engine.with_request_limit_for_test(Duration::from_secs(2 * 60 * 60));
    let dir = tempfile::tempdir().unwrap();
    let app = container_name("app-test", "app");
    docker.set_state(&container_name("app-test", "init"), exited(0));
    docker.set_state(
        &app,
        json!({
            "Status": "running", "Running": true,
            "Health": {"Status": "unhealthy", "Log": [{"ExitCode": 1, "Output": "no response"}]},
        }),
    );
    let m = manager_with(engine, &dir);
    // 钉住 inspect：第一眼必须真读到 unhealthy，不能靠调度碰运气。
    let first = docker.hold(&format!("GET /containers/{app}/json"));
    let install = tokio::spawn({
        let compose = with_init("");
        async move { m.install(&compose, &[], super::langs()).await }
    });
    first.reached().await;
    let second = docker.hold(&format!("GET /containers/{app}/json"));
    first.release();
    // 旧代码读到 unhealthy 当场失败；还能再来一眼才说明它接着等了。
    tokio::time::timeout(Duration::from_secs(10), second.reached())
        .await
        .expect("判成不健康后没有再看一眼");
    assert!(!install.is_finished(), "判成不健康也要继续等到期限");
    docker.set_state(
        &app,
        json!({"Status": "running", "Running": true, "Health": {"Status": "healthy"}}),
    );
    second.release();
    let view = install.await.unwrap().unwrap();
    assert_eq!(
        (view.status, view.health),
        (PluginStatus::Running, Some(Health::Healthy))
    );
}

#[tokio::test(start_paused = true)]
async fn a_pending_container_that_stays_unhealthy_is_named_when_the_deadline_expires() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let db = container_name("app-test", "db");
    docker.set_state(
        &db,
        json!({
            "Status": "running", "Running": true,
            "Health": {"Status": "unhealthy", "Log": [{"ExitCode": 1, "Output": "no response"}]},
        }),
    );
    docker.set_state(
        &container_name("app-test", "app"),
        json!({"Status": "running", "Running": true, "Health": {"Status": "starting"}}),
    );
    let mut m = manager_with(engine, &dir);
    m.cfg.install_timeout = Duration::ZERO;
    let compose = package(
        "  db:\n    image: postgres\n    healthcheck: {test: ['CMD', 'pg_isready']}\n  \
         app:\n    image: nginx\n    depends_on:\n      db: {condition: service_healthy}\n",
        "  permissions: []",
    );
    let error = m
        .install(&compose, &[], super::langs())
        .await
        .unwrap_err()
        .to_string();
    // 报的是等着的那一方的依赖：只有 db 进了没就绪名单，还在启动的 app 不算。
    assert!(error.contains("no response"), "{error}");
    assert!(
        error.contains(&format!("and {db} never became ready")),
        "{error}"
    );
}
