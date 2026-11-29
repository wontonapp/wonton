//! 地址丢了标为异常、端口不改开，回来后核对恢复；核心在 DHCP 变化后重启把端口搬过去。

use super::*;

#[tokio::test]
async fn a_lost_address_degrades_the_plugin_until_it_comes_back() {
    let (docker, m, detected, _dir) = on(office()).await;
    let compose = samba("");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let mut unplugged = office();
    unplugged.routes.clear();
    *detected.lock().unwrap() = Ok(unplugged);
    m.lan_pass(&Languages::default()).await.unwrap();
    let PluginStatus::Degraded { reason } = status(&m) else {
        panic!("应标为异常：{:?}", status(&m));
    };
    assert!(
        reason.contains(&super::message("plugin-settings-lan-no-default-route", &[],)),
        "{reason}"
    );
    let before = docker.writes().len();
    m.lan_pass(&Languages::default()).await.unwrap();
    assert_eq!(docker.writes().len(), before, "端口不改开到别的地址上");

    // 地址回来了，发布的地址没变：不重建，核对后恢复。
    *detected.lock().unwrap() = Ok(office());
    m.lan_pass(&Languages::default()).await.unwrap();
    assert_eq!(status(&m), PluginStatus::Running);
    assert!(
        !docker.writes()[before..]
            .iter()
            .any(|w| w.starts_with("DELETE")),
        "{:?}",
        docker.writes()
    );
}

#[tokio::test]
async fn a_core_restarted_after_a_dhcp_change_moves_the_ports() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let detected: Host = Arc::new(Mutex::new(Ok(office())));
    let lan = || Lan::new(Detector::Fixed(detected.clone()), None);
    let first = manager_with(engine.clone(), &dir).with_lan(lan());
    let compose = samba("");
    first
        .install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    // 宿主重启，地址变了：容器发布不到旧地址上，起不来（Docker 删不掉它们之前，这里直接让它不在）。
    engine
        .remove_container("wonton-app-test--samba")
        .await
        .unwrap();
    *detected.lock().unwrap() = Ok(host(&["192.168.0.14"]));
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan()));
    m.restore().await.unwrap();
    // 容器不在，核对按检测到的新地址重建，端口直接搬过去。
    assert_eq!(status(&m), PluginStatus::Running);
    m.lan_pass(&Languages::default()).await.unwrap();
    assert_eq!(status(&m), PluginStatus::Running);
    let bindings = &created(&docker, "samba")["HostConfig"]["PortBindings"];
    assert_eq!(bindings["445/tcp"], binding("192.168.0.14", "445"));
}
