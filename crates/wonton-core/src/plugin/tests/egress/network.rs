//! 插件网络能不能出网：没有声明 `network.egress` 的网络是内部网络，核心在容器里时连宿主也隔着；重启后能出网的报出来。

use super::*;

#[tokio::test]
async fn plugins_get_no_way_out_unless_they_declare_network_egress() {
    // 核心在容器里：内部网络，网桥在宿主上也没有地址，插件连宿主上的服务也访问不到；核心加入网络访问插件。
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    manager_in_container(engine, &dir)
        .install(&app(""), &[], super::langs())
        .await
        .unwrap();
    assert_eq!(created(&docker), (true, json!(ISOLATED), json!(ISOLATED)));
    let connect = "POST /networks/wonton-app-test/connect".to_owned();
    assert!(docker.writes().contains(&connect), "{:?}", docker.writes());

    // 核心直接跑在宿主上：它要经网桥访问插件，只能是普通的内部网络。
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    manager_with(engine, &dir)
        .install(&app(""), &[], super::langs())
        .await
        .unwrap();
    assert_eq!(created(&docker), (true, Value::Null, Value::Null));

    // 声明了 network.egress：普通桥接网络，能访问外网和局域网。
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let granted = vec!["network.egress".parse().unwrap()];
    manager_in_container(engine, &dir)
        .install(&app("network.egress"), &granted, super::langs())
        .await
        .unwrap();
    assert_eq!(created(&docker), (false, Value::Null, Value::Null));
    // 核心以低于默认（0）的优先级接入：默认路由和发布的端口留在核心自己的网络上（#90）。
    let priority = docker.gateway_priority("wonton-app-test");
    assert!(
        priority.is_some_and(|p| p < 0),
        "writes={:?}",
        docker.writes()
    );
}

#[tokio::test]
async fn a_plugin_network_that_can_reach_out_without_egress_is_reported_after_restart() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let id = PluginId::parse("app.test").unwrap();
    Store::open(dir.path().join("plugins"))
        .unwrap()
        .save(&InstalledRecord {
            lifecycle: Default::default(),
            lan_webui: false,
            relays: Vec::new(),
            firewalled: false,
            proxied: false,
            bundled: false,
            id: id.clone(),
            version: "1.0.0".into(),
            source: app(""),
            files: Default::default(),
            limits: Default::default(),
            granted_permissions: Vec::new(),
            enabled_permissions: Vec::new(),
            devices: Vec::new(),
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
    docker.add_container(&container_name("app-test", "web"), "app.test");
    docker.add_container("wonton-core", "app.other");
    let ipam = json!({"Config": [{
        "Subnet": "172.30.0.0/24", "IPRange": "172.30.0.0/25", "Gateway": "172.30.0.1",
    }]});
    // 网络是普通桥接网络，插件没声明 network.egress 也能出网。
    docker.add_network(
        "wonton-app-test",
        "app.test",
        json!({"Internal": false, "IPAM": ipam}),
    );
    let m = manager_in_container(engine.clone(), &dir);
    m.restore().await.unwrap();
    let status = m.list().remove(0).status;
    assert!(
        matches!(status, PluginStatus::Degraded { .. }),
        "{status:?}"
    );

    let isolated = json!({"Internal": true, "IPAM": ipam, "Options": {
        "com.docker.network.bridge.gateway_mode_ipv4": ISOLATED,
        "com.docker.network.bridge.gateway_mode_ipv6": ISOLATED,
    }});
    docker.add_network("wonton-app-test", "app.test", isolated);
    let m = manager_in_container(engine, &dir);
    m.restore().await.unwrap();
    assert_eq!(m.list().remove(0).status, PluginStatus::Running);
}
