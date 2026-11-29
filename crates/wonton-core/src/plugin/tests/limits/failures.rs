//! 更新容器失败：错误点名服务，记录先写，重试幂等。

use super::*;

#[tokio::test]
async fn a_failing_container_update_names_the_service_and_keeps_the_record() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    let compose = package(
        "  web:\n    image: example/web\n  worker:\n    image: example/worker\n",
        "  permissions: []",
    );
    manager
        .install(&compose, &[], super::langs())
        .await
        .unwrap();
    docker.fail_updates(Some("boom"));

    let error = manager
        .set_limits(id.clone(), memory_only(6 * GIB as u64), Default::default())
        .await
        .unwrap_err();
    // 内层是 from_bollard 的 rejected（context 由调用点拼），外层补「Service web：」。
    let rejected = super::message(
        "plugin-install-docker-rejected",
        &[
            (
                "context",
                &super::message(
                    "plugin-settings-limits-update-container",
                    &[("name", "wonton-app-test--web")],
                ),
            ),
            ("error", "boom"),
        ],
    );
    let expected = super::message(
        "plugin-install-service-error",
        &[("service", "web"), ("error", &rejected)],
    );
    assert!(error.to_string().contains(&expected), "{error}");
    // 记录先写：重试是幂等的，第二次没有 fail_updates 就能全部更新。
    assert_eq!(record_of(&dir, &id).limits, memory_only(6 * GIB as u64));
    docker.fail_updates(None);
    manager
        .set_limits(id, memory_only(6 * GIB as u64), Default::default())
        .await
        .unwrap();
}
