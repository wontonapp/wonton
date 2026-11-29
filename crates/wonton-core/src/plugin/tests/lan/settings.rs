//! 设置列出网卡和候选地址、校验新选择；环境固定的地址不能改。

use super::*;

#[tokio::test]
async fn settings_list_interfaces_and_check_new_choices() {
    let (docker, m, _, _dir) = on(office()).await;
    let compose = samba("");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let langs = Languages::default();
    let settings = m.lan_settings(&langs).await.unwrap();
    assert_eq!(settings.choice, LanChoice::Auto);
    assert!(!settings.fixed_by_environment);
    assert_eq!(settings.addresses.len(), 1);
    assert_eq!(settings.addresses[0].address, "192.168.0.10");
    assert_eq!(settings.addresses[0].interface.as_deref(), Some("eno1"));
    // Docker 的网桥按 Docker 的网络列表认出来，不进候选。
    let kinds: Vec<(&str, LanInterfaceKind)> = settings
        .interfaces
        .iter()
        .map(|i| (i.name.as_str(), i.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("eno1", LanInterfaceKind::Ethernet),
            ("tailscale0", LanInterfaceKind::Tunnel),
            ("wlp2s0", LanInterfaceKind::Wifi)
        ]
    );
    let eno1: Vec<(&str, bool)> = settings.interfaces[0]
        .addresses
        .iter()
        .map(|a| (a.address.as_str(), a.proxied))
        .collect();
    assert_eq!(eno1, [("192.168.0.10", false), ("fd00::10", true)]);
    assert_eq!(settings.plugins.len(), 1);
    assert_eq!(settings.plugins[0].ports.len(), 2);

    let manual = |interfaces: &[&str], addresses: &[&str]| LanChoice::Manual {
        interfaces: interfaces.iter().map(|s| (*s).to_owned()).collect(),
        addresses: addresses.iter().map(|s| (*s).to_owned()).collect(),
    };
    for (choice, kind) in [
        (manual(&[], &[]), "invalid_input"),
        (manual(&["docker0"], &[]), "invalid_input"),
        (manual(&[], &["2001:db8::1"]), "invalid_input"),
        (LanChoice::Unknown, "invalid_input"),
    ] {
        let err = m.set_lan_choice(choice, langs.clone()).await.unwrap_err();
        assert_eq!(err.kind(), kind, "{err}");
    }
    // 加一个 IPv6 地址：选择存下，插件按新地址重建，做完再返回。
    let choice = manual(&["eno1"], &["fd00::10"]);
    let settings = m
        .set_lan_choice(choice.clone(), langs.clone())
        .await
        .unwrap();
    assert_eq!(settings.choice, choice);
    let addresses: Vec<(&str, bool)> = settings
        .addresses
        .iter()
        .map(|a| (a.address.as_str(), a.proxied))
        .collect();
    assert_eq!(addresses, [("192.168.0.10", false), ("fd00::10", true)]);
    let bindings = &created(&docker, "samba")["HostConfig"]["PortBindings"];
    assert_eq!(
        bindings["445/tcp"],
        json!([
            {"HostIp": "192.168.0.10", "HostPort": "445"},
            {"HostIp": "fd00::10", "HostPort": "445"}
        ])
    );
    assert_eq!(
        m.lan_settings(&langs).await.unwrap().choice,
        choice,
        "选择存下了"
    );
}

#[tokio::test]
async fn addresses_fixed_by_the_environment_cannot_be_changed() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let detected: Host = Arc::new(Mutex::new(Err("不该用到".into())));
    let fixed = vec!["192.168.0.10".parse().unwrap()];
    let lan = Lan::new(Detector::Fixed(detected), Some(fixed));
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan));
    // 检测不了网卡时照样用指定的地址。
    let settings = m.lan_settings(&Languages::default()).await.unwrap();
    assert!(settings.fixed_by_environment);
    assert_eq!(settings.addresses[0].address, "192.168.0.10");
    assert_eq!(settings.addresses[0].interface, None);
    let err = m
        .set_lan_choice(LanChoice::Auto, Languages::default())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "conflict", "{err}");
}
