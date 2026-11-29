//! 端口只发布在选出的地址上，出网插件发布在自己的网络上；没装完留下的网络清掉，主人建的不动。

use super::*;

#[tokio::test]
async fn ports_are_published_only_on_the_chosen_address() {
    let (docker, m, _, _dir) = on(office()).await;
    let compose = samba("");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();

    let samba = created(&docker, "samba");
    let bindings = &samba["HostConfig"]["PortBindings"];
    assert_eq!(bindings["445/tcp"], binding("192.168.0.10", "445"));
    assert_eq!(bindings["137/udp"], binding("192.168.0.10", "137"));
    assert_eq!(samba["ExposedPorts"], json!({"445/tcp": {}, "137/udp": {}}));
    let env = env_of_container(&docker, "wonton-app-test--samba");
    assert_eq!(env["ADDRESSES"], "192.168.0.10");
    // 插件网络是内部网络，Docker 不在上面发布端口：samba 另接一个关掉伪装的网络，默认路由也走它。
    let lan = docker
        .network("wonton-app-test--lan")
        .expect("建了局域网的网络");
    assert_eq!(lan["Internal"], json!(false));
    assert_eq!(
        lan["Options"]["com.docker.network.bridge.enable_ip_masquerade"],
        "false"
    );
    let endpoints = &samba["NetworkingConfig"]["EndpointsConfig"];
    assert_eq!(endpoints["wonton-app-test--lan"]["GwPriority"], json!(1));
    assert!(endpoints["wonton-app-test"].is_object(), "仍在插件网络里");
    // 没列在 lan.ports 里的服务什么都不开。
    let web = created(&docker, "web");
    assert_eq!(web["HostConfig"]["PortBindings"], Value::Null);
    let web_endpoints = web["NetworkingConfig"]["EndpointsConfig"]
        .as_object()
        .unwrap();
    assert_eq!(web_endpoints.len(), 1);

    // 卸载时连同局域网的网络一起删。
    let id = PluginId::parse("app.test").unwrap();
    m.uninstall(&id, false, &super::langs()).await.unwrap();
    assert_eq!(docker.networks(), ["bridge"]);
}

#[tokio::test]
async fn egress_plugins_publish_on_their_own_network() {
    let (docker, m, _, _dir) = on(office()).await;
    let compose = samba(", network.egress");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    assert_eq!(docker.network("wonton-app-test--lan"), None);
    let samba = created(&docker, "samba");
    let endpoints = samba["NetworkingConfig"]["EndpointsConfig"]
        .as_object()
        .unwrap();
    assert_eq!(endpoints.len(), 1);
    let bindings = &samba["HostConfig"]["PortBindings"];
    assert_eq!(bindings["445/tcp"], binding("192.168.0.10", "445"));
}

/// 和插件网络一样：上次没装完留下的清掉，主人建的不动。
#[tokio::test]
async fn a_leftover_lan_network_is_replaced_but_one_the_owner_created_is_refused() {
    const LAN: &str = "wonton-app-test--lan";
    let (docker, m, _, _dir) = on(office()).await;
    docker.add_network(LAN, "app.test", json!({}));
    let compose = samba("");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    assert_eq!(docker.network(LAN).unwrap()["Name"], json!(LAN));

    m.uninstall(
        &PluginId::parse("app.test").unwrap(),
        false,
        &super::langs(),
    )
    .await
    .unwrap();
    docker.add_unlabeled_network(LAN);
    let err = m
        .install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "conflict", "{err}");
    assert!(err.to_string().contains(LAN), "{err}");
    assert_eq!(docker.network(LAN), Some(json!({})));
    assert_eq!(docker.network("wonton-app-test"), None);
}
