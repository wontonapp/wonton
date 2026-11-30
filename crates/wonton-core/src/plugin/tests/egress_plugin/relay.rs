//! 中转放在哪：宿主网络服务拿插件网络里的固定地址，诊断容器也接在插件网络上；
//! 出口换版本只换中转目标，不重启消费者。

use super::*;

/// 宿主网络的服务过不了别名：代理写出口容器在插件网络里的固定地址（核心地址的前一个，[`egress_address`]）。
#[tokio::test]
async fn host_networked_services_proxy_through_the_pinned_relay_address() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_in_instance(engine, &dir, "hst").with_egress(Egress::default()));
    let compose = package(
        "  esp:\n    image: esphome/esphome\n    network_mode: host",
        "  permissions: [network.egress, network.host]",
    );
    let grants = PluginPackage::parse(&compose, &super::langs())
        .unwrap()
        .manifest
        .permissions;
    m.install(&compose, &grants, super::langs()).await.unwrap();
    m.set_egress_proxy(
        update(Some("http://proxy.lan:1"), false, &["app.test"]),
        Languages::from_header(Some("zh")),
    )
    .await
    .unwrap();

    let network = "wonton-hst--app-test";
    let request = docker.network(network).unwrap();
    let subnet: Ipv4Net = request["IPAM"]["Config"][0]["Subnet"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let address = Ipv4Addr::from(subnet.broadcast().to_bits() - 2).to_string();
    assert_eq!(
        env_of_container(&docker, "wonton-hst--app-test--esp")["HTTP_PROXY"],
        format!("http://{address}:3128")
    );
    let pinned = docker
        .endpoint(network, &m.cfg.instance.egress())
        .expect("出口容器接在插件网络上");
    assert_eq!(pinned["IPAMConfig"]["IPv4Address"], address.as_str());
}

#[tokio::test]
async fn egress_plugin_diagnosis_uses_the_provider_network() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    docker.add_image_container("wonton-core", "wonton/core:test");
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_in_container(engine, &dir).with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    docker.set_output("wonton-egress-check", 0, "null", "");
    m.set_egress_proxy(update(None, true, &[]), Languages::default())
        .await
        .unwrap();
    let created = docker.created("wonton-egress-check").unwrap();
    assert_eq!(created["HostConfig"]["NetworkMode"], "wonton-app-proxy");
}

#[tokio::test]
async fn egress_plugin_upgrade_retargets_relay_without_restarting_consumers() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    m.set_egress_proxy(update(None, true, &[]), Languages::default())
        .await
        .unwrap();
    install(&m, &consumer("app.out")).await;
    let upgraded = proxy_app("app.proxy")
        .replace("1.0.0", "1.0.1")
        .replace("port: 7890", "port: 7891");
    let upgraded = PluginPackage::parse(&upgraded, &super::langs()).unwrap();
    let grants = upgraded.manifest.permissions.clone();
    m.upgrade_upload(
        &PluginId::parse("app.proxy").unwrap(),
        upgraded,
        grants,
        Vec::new(),
        false,
        &[],
        &Default::default(),
        &super::langs(),
    )
    .await
    .unwrap();
    assert_eq!(m.egress_config().unwrap().url.unwrap().port, 7891);
    assert_eq!(starts(&docker, "wonton-app-out--web"), 1);
    assert_eq!(starts(&docker, "wonton-egress"), 2);
}
