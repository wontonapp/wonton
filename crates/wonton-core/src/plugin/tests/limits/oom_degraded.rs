//! OOMKilled 的容器标为异常并说明是内存原因；定期核对和核心重启后的核对都一样。

use super::*;

#[tokio::test]
async fn an_oomkilled_container_is_degraded_with_the_memory_reason() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, dir) = manager_on(&host).await;
    let engine = manager.engine.clone();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();

    let web = container_name("app-test", "web");
    docker.set_state(
        &web,
        json!({"Status": "restarting", "Running": false, "OOMKilled": true, "ExitCode": 137}),
    );
    // 运行中的插件被 OOM：定期核对（watch → check_now）标为异常，不依赖事件。
    manager.watch_containers().await;
    let view = only(manager.list());
    let PluginStatus::Degraded { reason } = view.status else {
        panic!("{:?}", view.status);
    };
    let en = Languages::from_header(Some("en"));
    let expected = crate::l10n::text(
        &en,
        "plugin-install-oom-reason",
        &[
            ("service", "web".into()),
            (
                "limit",
                crate::l10n::text(
                    &en,
                    "plugin-install-oom-limit-service",
                    &[("size", "8 GB".into())],
                )
                .into(),
            ),
        ],
    );
    assert!(reason.contains(&expected), "{reason}");
    assert!(reason.contains("8 GB"), "{reason}");

    // 核心重启后的核对（restore → check_now）同样如此。
    let restarted = manager_with(engine, &dir).with_host(host.paths());
    restarted.restore().await.unwrap();
    let view = only(restarted.list());
    let PluginStatus::Degraded { reason } = view.status else {
        panic!("{:?}", view.status);
    };
    assert!(reason.contains(&expected), "{reason}");
}
