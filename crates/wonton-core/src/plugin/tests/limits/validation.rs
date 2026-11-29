//! 非法取值：compose 的资源字段和主人给的上限都点名服务和字段，拒绝时不改记录。

use super::*;

#[tokio::test]
async fn invalid_resource_values_name_the_service_and_field() {
    for (field, value) in [
        ("mem_limit", "0"),
        ("mem_reservation", "bad"),
        ("cpus", "0"),
        ("cpu_shares", "0"),
        ("pids_limit", "0"),
    ] {
        let host = FakeHost::empty();
        let (_docker, manager, _dir) = manager_on(&host).await;
        let compose = plugin(&format!("    {field}: {value}\n"), "");
        let error = manager
            .install(&compose, &[], super::langs())
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("web"), "{field}: {error}");
        assert!(error.contains(field), "{field}: {error}");
    }
}

#[tokio::test]
async fn invalid_owner_limit_is_rejected_before_record_change() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (_docker, manager, dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    let error = manager
        .set_limits(
            super::super::PluginId::parse("app.test").unwrap(),
            wonton_protocol::PluginLimits {
                memory: Some(5 * 1024 * 1024),
                cpu_percent: None,
            },
            Default::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "invalid_input");
    let record = record_of(&dir, &super::super::PluginId::parse("app.test").unwrap());
    assert_eq!(record.limits, Default::default());
}
