//! 拒绝：插件没装，插件正忙。

use super::*;

#[tokio::test]
async fn limits_of_a_missing_plugin_are_reported() {
    let host = FakeHost::empty();
    let (_docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let error = manager
        .set_limits(
            PluginId::parse("app.missing").unwrap(),
            Default::default(),
            Default::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "not_installed");
}

#[tokio::test]
async fn limits_are_refused_while_the_plugin_is_busy() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (_docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    manager
        .plugins
        .write()
        .unwrap()
        .get_mut(&id)
        .unwrap()
        .status = PluginStatus::Upgrading;

    let error = manager
        .set_limits(id, memory_only(6 * GIB as u64), Default::default())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "conflict");
}
