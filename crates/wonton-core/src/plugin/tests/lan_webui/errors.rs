//! 失败即停：打开失败说出原因并保持关闭，关闭失败不重新开端口，没有开关的插件拒绝。

use super::*;

#[tokio::test]
async fn opening_reports_why_it_failed_and_keeps_the_switch_off() {
    let (docker, m, detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();

    // 选不出地址：直接报错，容器不动。
    *detected.lock().unwrap() = Err("读不了网卡".into());
    let before = docker.writes().len();
    let err = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, crate::plugin::InstallError::LanUnavailable(_)),
        "{err:?}"
    );
    assert_eq!(docker.writes().len(), before);
    *detected.lock().unwrap() = Ok(office());

    // 端口被别的插件开着：冲突。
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
    let err = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, crate::plugin::InstallError::Conflict(_)),
        "{err:?}"
    );
    m.uninstall(
        &PluginId::parse("app.other").unwrap(),
        false,
        &super::langs(),
    )
    .await
    .unwrap();

    // 重建失败：报错，开关退回去；拉不到镜像时退回去也失败，插件标为异常，再试一次能恢复。
    docker.fail_pulls(Some("拉不到镜像"));
    let err = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("拉不到镜像"), "{err}");
    let detail = m.installed_detail(&id(), &Languages::default()).unwrap();
    assert!(!detail.lan_webui.unwrap().enabled);
    assert!(matches!(status(&m), PluginStatus::Degraded { .. }));
    docker.fail_pulls(None);
    m.set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    assert_eq!(status(&m), PluginStatus::Running);
}

#[tokio::test]
async fn closing_never_reopens_the_port_when_it_fails() {
    let (docker, m, _detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = app(port, OWN_LOGIN, "A: b", "");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    m.set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    let enabled = |m: &PluginManager| {
        let detail = m.installed_detail(&id(), &Languages::default()).unwrap();
        detail.lan_webui.unwrap().enabled
    };

    // 别的服务不健康：端口照样关得掉（按服务算，关的是网页的端口），插件是异常；定期检测不开回去，
    // 那个服务好了就恢复，网页不再重建。
    let smb = container_name("app-test", "smb");
    let health = |status| serde_json::json!({"Status": "running", "Running": true, "Health": {"Status": status}});
    docker.set_state(&smb, health("unhealthy"));
    m.set_lan_webui(id(), false, Languages::default())
        .await
        .unwrap();
    assert!(!enabled(&m));
    assert!(matches!(status(&m), PluginStatus::Degraded { .. }));
    let closed = docker.writes().len();
    m.lan_pass(&Languages::default()).await.unwrap();
    assert_eq!(published(&docker, "web"), Value::Null);
    assert!(!enabled(&m));
    assert!(matches!(status(&m), PluginStatus::Degraded { .. }));
    docker.set_state(&smb, health("healthy"));
    // 端口已经关了，局域网检测没事可做：由巡检发现容器好了。
    m.lan_pass(&Languages::default()).await.unwrap();
    m.watch_containers().await;
    assert_eq!(status(&m), PluginStatus::Running);
    assert_eq!(published(&docker, "web"), Value::Null);
    assert!(
        !docker.writes()[closed..].iter().any(|w| w.contains("web")),
        "端口已经关了，网页不重建"
    );

    // 重建失败，端口还开着：定期检测接着关。
    m.set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    docker.fail_pulls(Some("拉不到镜像"));
    m.set_lan_webui(id(), false, Languages::default())
        .await
        .unwrap_err();
    assert!(!enabled(&m));
    docker.fail_pulls(None);
    m.lan_pass(&Languages::default()).await.unwrap();
    assert_eq!(status(&m), PluginStatus::Running);
    assert_eq!(published(&docker, "web"), Value::Null);
}

#[tokio::test]
async fn plugins_without_the_switch_refuse_it() {
    let (_docker, m, _detected, _dir) = on(office()).await;
    let compose = package(
        "  smb:\n    image: example/samba",
        "  lan: {ports: [{service: smb, port: 445}]}\n  permissions: [network.lan]",
    );
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let err = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap_err();
    assert!(
        matches!(err, crate::plugin::InstallError::Invalid(_)),
        "{err:?}"
    );
    let detail = m.installed_detail(&id(), &Languages::default()).unwrap();
    assert_eq!(detail.lan_webui, None);
}
