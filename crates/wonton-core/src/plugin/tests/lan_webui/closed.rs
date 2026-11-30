//! 默认关闭：关着的端口不发布、不接局域网网络、不要地址，也不和别的插件冲突。

use super::*;

#[tokio::test]
async fn closed_ports_are_not_published_and_need_no_address() {
    let (docker, m, detected, _dir) = on(office()).await;
    *detected.lock().unwrap() = Err("读不了网卡".into());
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "");

    let preview = m
        .preview_install(&parsed(&compose), &Languages::default())
        .await
        .unwrap();
    assert_eq!(preview.blocked, None);
    let offer = preview.lan_webui.expect("有开关");
    assert!(!offer.enabled);
    let tcp = LanPort {
        port,
        protocol: LanProtocol::Tcp,
    };
    assert_eq!(offer.ports, [tcp]);

    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    assert_eq!(published(&docker, "web"), Value::Null);
    assert_eq!(docker.network("wonton-app-test--lan"), None);
    let endpoints = created(&docker, "web")["NetworkingConfig"]["EndpointsConfig"].clone();
    assert_eq!(endpoints.as_object().unwrap().len(), 1, "不接 --lan 网络");
    let env = env_of_container(&docker, "wonton-app-test--web");
    assert_eq!(env["ADDRESSES"], "");
    assert!(m.lan_plugins().is_empty(), "没有开着的端口，不用检测");
    let detail = m.installed_detail(&id(), &Languages::default()).unwrap();
    assert!(!detail.lan_webui.unwrap().enabled);
}

#[tokio::test]
async fn closed_ports_do_not_conflict_with_other_plugins() {
    let (_docker, m, _detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let other = package(
        "  smb:\n    image: example/samba",
        &format!(
            "  lan: {{ports: [{{service: smb, port: {port}}}]}}\n  permissions: [network.lan]"
        ),
    )
    .replace("app.test", "app.other");
    m.install(&other, &granted(&other), super::langs())
        .await
        .unwrap();
}
