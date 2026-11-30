//! 选中哪个代理、切换、重启后恢复，以及卸载中的代理不能再被选中。

use super::*;

#[tokio::test]
async fn egress_plugin_selection_switches_only_relay_between_providers_and_survives_restore() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_in_instance(engine.clone(), &dir, "emc").with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    install(&m, &consumer("app.out")).await;
    let langs = Languages::from_header(Some("zh"));
    let unselected = m.egress_settings(&langs).unwrap();
    assert_eq!(unselected.source, EgressProxySource::Unset);
    assert_eq!(unselected.provider.unwrap().id, "app.proxy");
    assert_eq!(
        unselected
            .restarts
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        ["app.out"]
    );
    let changed = m
        .set_egress_proxy(update(None, true, &[]), langs.clone())
        .await
        .unwrap_err();
    assert_eq!(changed.kind(), "changed");
    let selected = m
        .set_egress_proxy(update(None, true, &["app.out"]), langs.clone())
        .await
        .unwrap();
    assert_eq!(selected.source, EgressProxySource::Plugin);
    assert_eq!(selected.url, None);
    let provider = selected.provider.unwrap();
    assert_eq!(provider.id, "app.proxy");
    assert_eq!(provider.title, "测试");
    let proxy = "wonton-emc--app-proxy--proxy";
    let out = "wonton-emc--app-out--web";
    let relay = "wonton-emc--egress";
    assert!(!env_of_container(&docker, proxy).contains_key("HTTP_PROXY"));
    assert_eq!(
        env_of_container(&docker, out)["HTTP_PROXY"],
        super::super::super::egress::PROXY_URL
    );
    assert_eq!(starts(&docker, proxy), 1);
    assert_eq!(starts(&docker, out), 2);
    assert!(docker.endpoint("wonton-emc--app-proxy", relay).is_some());
    assert_eq!(
        m.egress_config().unwrap().url.unwrap().text(),
        format!("http://{proxy}:7890")
    );
    let stored = m.store.egress_settings().unwrap().unwrap();
    assert!(stored.use_plugin);
    assert_eq!(stored.url, None);
    let restarted = Arc::new(
        manager_in_instance(engine, &dir, "emc")
            .with_lan(lan())
            .with_egress(Egress::default()),
    );
    restarted.restore().await.unwrap();
    let restored = restarted.egress_settings(&langs).unwrap();
    assert_eq!(restored.source, EgressProxySource::Plugin);
    assert_eq!(restored.provider.unwrap().id, "app.proxy");
    assert!(
        restarted
            .list()
            .iter()
            .all(|p| p.status == PluginStatus::Running)
    );
    let manual = restarted
        .set_egress_proxy(
            update(Some("http://proxy.lan:1"), false, &[]),
            langs.clone(),
        )
        .await
        .unwrap();
    assert_eq!(manual.source, EgressProxySource::Settings);
    assert_eq!(starts(&docker, out), 2);
    assert_eq!(starts(&docker, proxy), 1);
    assert_eq!(starts(&docker, relay), 2);
    restarted
        .set_egress_proxy(update(None, true, &[]), langs.clone())
        .await
        .unwrap();
    assert_eq!(starts(&docker, out), 2);
    assert_eq!(starts(&docker, relay), 3);
    restarted
        .set_egress_proxy(update(None, false, &["app.out"]), langs)
        .await
        .unwrap();
    assert_eq!(starts(&docker, out), 3);
    assert_eq!(starts(&docker, proxy), 1);
    assert!(!env_of_container(&docker, out).contains_key("HTTP_PROXY"));
    restarted
        .uninstall(
            &PluginId::parse("app.proxy").unwrap(),
            false,
            &super::langs(),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn egress_plugin_being_uninstalled_cannot_be_selected_even_at_the_same_manual_address() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    m.set_egress_proxy(
        update(Some("http://wonton-app-proxy--proxy:7890"), false, &[]),
        Languages::default(),
    )
    .await
    .unwrap();
    let hold = docker.hold("DELETE /containers/wonton-app-proxy--proxy");
    let uninstall = tokio::spawn({
        let m = m.clone();
        async move {
            m.uninstall(
                &PluginId::parse("app.proxy").unwrap(),
                false,
                &super::langs(),
            )
            .await
        }
    });
    hold.reached().await;
    let selection = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        m.set_egress_proxy(update(None, true, &[]), Languages::default()),
    )
    .await;
    hold.release();
    uninstall.await.unwrap().unwrap();
    // 出口插件在卸载，挡是等着它走完。
    assert_eq!(
        selection.unwrap().unwrap_err().kind(),
        "egress_proxy_waiting"
    );
    assert_eq!(
        m.egress_settings(&Languages::default()).unwrap().source,
        EgressProxySource::Settings
    );
}
