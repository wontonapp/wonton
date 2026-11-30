//! 代理失败挡消费者，但出口插件自己还能装、升级和重装；上游不通只警告、不挡安装。

use super::*;

#[tokio::test]
async fn egress_plugin_failures_block_consumers_but_allow_provider_install_upgrade_and_reinstall() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Mutex::new(Scripted::default()));
    let m = Arc::new(
        manager_with(engine, &dir)
            .with_lan(lan())
            .with_egress(Egress::default().with_prober(Prober::Fixed(script.clone()))),
    );
    install(&m, &proxy_app("app.proxy")).await;
    let langs = Languages::default();
    m.set_egress_proxy(update(None, true, &[]), langs.clone())
        .await
        .unwrap();
    let name = "wonton-app-proxy--proxy";
    for (state, expected) in [
        (
            json!({"Status": "exited", "Running": false}),
            EgressFailure::ProxyUnreachable,
        ),
        (
            json!({"Status": "running", "Running": true, "Health": {"Status": "starting"}}),
            EgressFailure::Waiting,
        ),
        (
            json!({"Status": "running", "Running": true, "Health": {"Status": "unhealthy"}}),
            EgressFailure::ProxyUnreachable,
        ),
    ] {
        docker.set_state(name, state);
        m.probe_egress(&Languages::default()).await.unwrap();
        let found = m.egress_problem().unwrap();
        assert_eq!(found.reason, expected, "{}", found.message);
        assert_consumer_blocked(&m, &langs).await;
    }
    // 状态还说在运行、容器却没了：没有谁会自己去起它，如实报出来。
    m.engine.remove_container(name).await.unwrap();
    m.probe_egress(&Languages::default()).await.unwrap();
    let found = m.egress_problem().unwrap();
    assert_eq!(found.reason, EgressFailure::ProxyUnreachable);
    assert!(found.message.contains("no container"), "{}", found.message);
    docker.set_state(
        name,
        json!({"Status": "running", "Running": true, "Health": {"Status": "healthy"}}),
    );
    let upgraded = PluginPackage::parse(
        &proxy_app("app.proxy").replace("1.0.0", "1.0.1"),
        &super::langs(),
    )
    .unwrap();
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
    assert_eq!(m.list()[0].version, "1.0.1");
    assert!(!env_of_container(&docker, name).contains_key("HTTP_PROXY"));
    m.set_egress_proxy(update(None, false, &[]), langs)
        .await
        .unwrap();
    {
        let mut script = script.lock().unwrap();
        script.via_relay = Some("503".to_owned());
        script.direct = Some(wonton_protocol::EgressProblem {
            reason: EgressFailure::ProxyUnreachable,
            message: "broken host proxy".to_owned(),
        });
    }
    m.store
        .save_egress_settings(&super::super::super::egress::settings::StoredEgress {
            url: Some("http://proxy.lan:1".to_owned()),
            ..Default::default()
        })
        .unwrap();
    m.uninstall(
        &PluginId::parse("app.proxy").unwrap(),
        false,
        &super::langs(),
    )
    .await
    .unwrap();
    install(&m, &proxy_app("app.proxy")).await;
    assert!(!env_of_container(&docker, name).contains_key("HTTP_PROXY"));
}

#[tokio::test]
async fn egress_plugin_without_an_upstream_warns_but_does_not_block_installation() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Mutex::new(Scripted {
        via_relay: Some("TLS handshake failed".to_owned()),
        via_relay_later: Vec::new(),
        direct: Some(wonton_protocol::EgressProblem {
            reason: EgressFailure::UpstreamFailed,
            message: "CONNECT succeeded; upstream TLS unavailable".to_owned(),
        }),
    }));
    let m = Arc::new(
        manager_with(engine, &dir)
            .with_lan(lan())
            .with_egress(Egress::default().with_prober(Prober::Fixed(script))),
    );
    install(&m, &proxy_app("app.proxy")).await;
    let settings = m
        .set_egress_proxy(update(None, true, &[]), Languages::default())
        .await
        .unwrap();
    assert_eq!(
        settings.plugin_path.unwrap().problem.unwrap().reason,
        EgressFailure::UpstreamFailed
    );
    install(&m, &consumer("app.out")).await;
    assert_eq!(
        env_of_container(&docker, "wonton-app-out--web")["HTTP_PROXY"],
        super::super::super::egress::PROXY_URL
    );
}
