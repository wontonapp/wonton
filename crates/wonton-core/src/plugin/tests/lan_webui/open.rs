//! 打开开关：安装时打开、重建只动开端口的容器、同步地址消费者、保留主人的限额、答复要求。

use super::*;

#[tokio::test]
async fn the_switch_answers_with_the_same_requirements_as_the_detail() {
    let (_docker, m, _detected, _dir) = on(office()).await;
    let compose = app(web_port().await, OWN_LOGIN, "A: b", "").replace(
        "  permissions:",
        "  requirements: {memory: 2G}\n  permissions:",
    );
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let langs = Languages::default();

    let answer = m.set_lan_webui(id(), true, langs.clone()).await.unwrap();
    let detail = m.judged_detail(&id(), &langs).await.unwrap();
    assert!(!detail.requirements.is_empty());
    assert_eq!(answer.requirements, detail.requirements);
}

#[tokio::test]
async fn opening_at_install_publishes_the_port_and_survives_restart() {
    let (docker, m, _detected, dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "");
    let package = parsed(&compose);
    let granted = package.manifest.permissions.clone();
    m.install_user(package, &granted, true, super::langs())
        .await
        .unwrap();

    let key = format!("{port}/tcp");
    assert_eq!(
        published(&docker, "web")[&key],
        binding("192.168.0.10", &port.to_string())
    );
    let env = env_of_container(&docker, "wonton-app-test--web");
    assert_eq!(env["ADDRESSES"], "192.168.0.10");
    assert_eq!(m.lan_plugins().len(), 1);

    let record = super::super::store::Store::open(dir.path().join("plugins"))
        .unwrap()
        .load(&id())
        .unwrap()
        .unwrap();
    assert!(record.lan_webui);
}

#[tokio::test]
async fn switching_rebuilds_the_opening_containers_only() {
    let (docker, m, _detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", ", {service: smb, port: 445}");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    assert_eq!(published(&docker, "web"), Value::Null);
    let key = format!("{port}/tcp");

    let detail = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    assert!(detail.lan_webui.unwrap().enabled);
    let binding_on = binding("192.168.0.10", &port.to_string());
    assert_eq!(published(&docker, "web")[&key], binding_on);
    assert_eq!(m.lan_plugins()[0].1.ports.len(), 2);
    assert_eq!(status(&m), PluginStatus::Running);

    // 再设成一样的值：什么都不做。
    let before = docker.writes().len();
    m.set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    assert_eq!(docker.writes().len(), before);

    let detail = m
        .set_lan_webui(id(), false, Languages::default())
        .await
        .unwrap();
    assert!(!detail.lan_webui.unwrap().enabled);
    assert_eq!(published(&docker, "web"), Value::Null);
    assert_eq!(
        published(&docker, "smb")["445/tcp"],
        binding("192.168.0.10", "445"),
        "不用开关的端口一直开着"
    );
    assert_eq!(m.lan_plugins()[0].1.ports.len(), 1);
}

#[tokio::test]
async fn switching_updates_address_consumers_without_lan_ports() {
    let (docker, m, _detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "").replace(
        "  smb:\n    image: example/samba",
        "  smb:\n    image: example/samba\n    environment: {ADDRESSES: '${WONTON_LAN_ADDRESSES}'}\n  untouched:\n    image: nginx",
    );
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    assert_eq!(
        env_of_container(&docker, "wonton-app-test--smb")["ADDRESSES"],
        ""
    );
    for (enabled, addresses) in [(true, "192.168.0.10"), (false, "")] {
        let before = docker.writes().len();
        m.set_lan_webui(id(), enabled, Languages::default())
            .await
            .unwrap();
        assert_eq!(
            env_of_container(&docker, "wonton-app-test--smb")["ADDRESSES"],
            addresses
        );
        let writes = docker.writes()[before..].to_vec();
        assert!(writes.contains(&"DELETE /containers/wonton-app-test--smb".to_owned()));
        assert!(
            !writes
                .iter()
                .any(|w| w.contains("wonton-app-test--untouched")),
            "无关服务不动：{writes:?}"
        );
        assert_eq!(status(&m), PluginStatus::Running);
    }
}

#[tokio::test]
async fn switching_keeps_the_owners_limits() {
    let (docker, m, _detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let limits = wonton_protocol::PluginLimits {
        memory: Some(1 << 30),
        cpu_percent: Some(150),
    };
    m.set_limits(id(), limits, Languages::default())
        .await
        .unwrap();

    m.set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    let web = id().slug();
    let host = &docker.created(&container_name(&web, "web")).unwrap()["HostConfig"];
    assert_eq!(host["Memory"], serde_json::json!(1u64 << 30));
    assert_eq!(host["NanoCpus"], serde_json::json!(1_500_000_000i64));
}
