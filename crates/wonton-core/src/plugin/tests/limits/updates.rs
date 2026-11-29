//! 主人改上限：原地更新已有容器，恢复口径按 compose 值和宿主核数，算不出来就报错并保留记录。

use super::*;

#[tokio::test]
async fn owner_limits_update_existing_container_without_recreating_it() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    let id = super::super::PluginId::parse("app.test").unwrap();
    manager
        .set_limits(
            id,
            wonton_protocol::PluginLimits {
                memory: Some(6 * GIB as u64),
                cpu_percent: Some(150),
            },
            Default::default(),
        )
        .await
        .unwrap();
    let updated = host_config(&docker);
    assert_eq!(updated["Memory"], json!(6 * GIB));
    assert_eq!(updated["MemorySwap"], json!(6 * GIB));
    assert_eq!(updated["NanoCpus"], json!(1_500_000_000i64));
    assert!(
        docker
            .writes()
            .iter()
            .any(|write| write == "POST /containers/wonton-app-test--web/update")
    );
}

#[tokio::test]
async fn restoring_cpu_limit_uses_all_host_cpus() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    let id = super::super::PluginId::parse("app.test").unwrap();
    // 没设过 CPU 上限：不发 `NanoCpus`，不给容器平白加一个配额。
    manager
        .set_limits(id.clone(), memory_only(6 * GIB as u64), Default::default())
        .await
        .unwrap();
    assert_eq!(host_config(&docker)["NanoCpus"], Value::Null);

    manager
        .set_limits(id.clone(), limits(6 * GIB as u64, 150), Default::default())
        .await
        .unwrap();
    manager
        .set_limits(
            id,
            wonton_protocol::PluginLimits::default(),
            Default::default(),
        )
        .await
        .unwrap();
    assert_eq!(host_config(&docker)["NanoCpus"], json!(32_000_000_000i64));
}

#[tokio::test]
async fn restoring_memory_goes_back_to_the_compose_value() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("    mem_limit: 256m\n", ""), &[], super::langs())
        .await
        .unwrap();
    manager
        .set_limits(id.clone(), memory_only(6 * GIB as u64), Default::default())
        .await
        .unwrap();
    manager
        .set_limits(
            id,
            wonton_protocol::PluginLimits::default(),
            Default::default(),
        )
        .await
        .unwrap();
    assert_eq!(host_config(&docker)["Memory"], json!(256 * 1024 * 1024));
    assert_eq!(host_config(&docker)["MemorySwap"], json!(256 * 1024 * 1024));
}

#[tokio::test]
async fn restore_default_without_host_memory_is_reported_and_keeps_the_record() {
    let host = FakeHost::empty();
    let (docker, manager, dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    let set = memory_only(6 * GIB as u64);
    manager
        .set_limits(id.clone(), set, Default::default())
        .await
        .unwrap();
    let updates = |docker: &FakeDocker| {
        let writes = docker.writes();
        writes.iter().filter(|w| w.ends_with("/update")).count()
    };
    let before = updates(&docker);
    // compose 也没写 mem_limit：恢复默认算出来是不设，Docker 又把 0 当“不改”，如实报错。
    let error = manager
        .set_limits(id.clone(), Default::default(), Default::default())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "unsupported", "{error}");
    assert_eq!(updates(&docker), before);
    assert_eq!(record_of(&dir, &id).limits, set);
}
