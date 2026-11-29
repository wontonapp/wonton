//! 上限随记录持久化，核心重启和重建后照样还原。

use super::*;

#[tokio::test]
async fn limits_survive_a_core_restart_and_a_rebuild() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, dir) = manager_on(&host).await;
    let engine = manager.engine.clone();
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    Arc::new(manager)
        .set_limits(id.clone(), limits(6 * GIB as u64, 150), Default::default())
        .await
        .unwrap();

    let restarted = Arc::new(manager_with(engine, &dir).with_host(host.paths()));
    restarted.restore().await.unwrap();
    let host = host_config(&docker);
    assert_eq!(host["Memory"], json!(6 * GIB));
    assert_eq!(host["NanoCpus"], json!(1_500_000_000i64));
    assert_eq!(record_of(&dir, &id).limits, limits(6 * GIB as u64, 150));
}
