//! 默认上限：按服务设默认，compose 值和 requirements 覆盖，宿主内存未知时不设内存，配置的 slice 作容器父。

use super::*;

#[tokio::test]
async fn defaults_limit_each_service_without_a_compose_override() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;

    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();

    let host = host_config(&docker);
    assert_eq!(host["CpuShares"], json!(512));
    assert_eq!(host["Memory"], json!(8 * GIB));
    assert_eq!(host["MemorySwap"], json!(8 * GIB));
    assert_eq!(host["PidsLimit"], json!(4096));
    assert_eq!(host["OomScoreAdj"], json!(500));
    assert_eq!(host["MemoryReservation"], Value::Null);
    assert_eq!(host["NanoCpus"], Value::Null);
    assert_eq!(host["CgroupParent"], Value::Null);
}

#[tokio::test]
async fn compose_values_override_the_defaults() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let service = "    mem_limit: 256m\n    mem_reservation: 128m\n    cpus: \"1.5\"\n    cpu_shares: 1024\n    pids_limit: 64\n";

    manager
        .install(&plugin(service, ""), &[], super::langs())
        .await
        .unwrap();

    let host = host_config(&docker);
    assert_eq!(host["Memory"], json!(256 * 1024 * 1024));
    assert_eq!(host["MemorySwap"], json!(256 * 1024 * 1024));
    assert_eq!(host["MemoryReservation"], json!(128 * 1024 * 1024));
    assert_eq!(host["NanoCpus"], json!(1_500_000_000i64));
    assert_eq!(host["CpuShares"], json!(1024));
    assert_eq!(host["PidsLimit"], json!(64));
}

#[tokio::test]
async fn requirements_memory_can_raise_the_default_but_not_exceed_total() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;

    manager
        .install(
            &plugin("", "  requirements: {memory: 9G}\n"),
            &[],
            super::langs(),
        )
        .await
        .unwrap();

    assert_eq!(host_config(&docker)["Memory"], json!(9 * GIB));
}

#[tokio::test]
async fn unknown_host_memory_does_not_set_a_memory_limit() {
    let host = FakeHost::empty();
    let (docker, manager, _dir) = manager_on(&host).await;

    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();

    let host = host_config(&docker);
    assert_eq!(host["Memory"], Value::Null);
    assert_eq!(host["MemorySwap"], Value::Null);
    assert_eq!(host["CpuShares"], json!(512));
}

#[tokio::test]
async fn configured_slice_is_the_container_parent() {
    let host = FakeHost::empty();
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir)
        .with_host(host.paths())
        .with_plugin_slice(Some("wonton_plugins.slice".to_owned()));

    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();

    assert_eq!(
        host_config(&docker)["CgroupParent"],
        json!("wonton_plugins.slice")
    );
}
