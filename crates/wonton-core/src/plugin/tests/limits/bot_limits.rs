//! Bot 插件也能改自己的上限，不需要核心存的令牌。

use super::*;

#[tokio::test]
async fn a_bot_plugin_can_change_its_limits() {
    // 核心不存 Bot 的令牌，真的环境凑不齐插值，但改上限不需要它们。
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let id = PluginId::parse("app.test").unwrap();
    let source = package(
        "  web:\n    image: example/web\n    environment:\n      TOKEN: ${WONTON_MATRIX_ACCESS_TOKEN}",
        "  bot: {display_name: {zh: 测试, en: Test}}\n  permissions: [matrix.bot]",
    );
    Store::open(dir.path().join("plugins"))
        .unwrap()
        .save(&InstalledRecord {
            lifecycle: Default::default(),
            id: id.clone(),
            version: "1.0.0".into(),
            source,
            files: Default::default(),
            granted_permissions: vec![Permission::MatrixBot],
            enabled_permissions: Vec::new(),
            devices: Vec::new(),
            limits: Default::default(),
            lan_webui: false,
            relays: Vec::new(),
            firewalled: false,
            proxied: false,
            bundled: false,
            oidc_client_secret: None,
            installed_at: 1,
            entry_label: None,
            clients_entries: Default::default(),
            setup_done_ever: false,
            origin: None,
            written_by: None,
            ask_every_update: false,
            settings: Default::default(),
            settings_changed_ms: None,
            static_files: Default::default(),
            hosted: Vec::new(),
            gpu_vendor: None,
        })
        .unwrap();
    let web = container_name("app-test", "web");
    docker.add_container(&web, "app.test");
    let manager = Arc::new(manager_with(engine, &dir).with_host(host.paths()));
    manager.restore().await.unwrap();

    manager
        .set_limits(id, memory_only(6 * GIB as u64), Default::default())
        .await
        .unwrap();
    assert_eq!(host_config(&docker)["Memory"], json!(6 * GIB));
}
