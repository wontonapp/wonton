use super::*;

async fn install_after_provider_ready(bed: &Bed, request: InstallRequest) {
    let api = container_name("app-search", "api");
    bed.docker.set_start_state(
        &api,
        json!({
            "Status": "running", "Running": true, "Health": {"Status": "starting"}
        }),
    );
    let start = bed.docker.hold(&format!("POST /containers/{api}/start"));
    let manager = bed.manager.clone();
    let install = tokio::spawn(async move { manager.install_source(&request).await });
    tokio::time::timeout(Duration::from_secs(5), start.reached())
        .await
        .unwrap();
    let readiness = bed.docker.hold(&format!("GET /containers/{api}/json"));
    start.release();
    tokio::time::timeout(Duration::from_secs(5), readiness.reached())
        .await
        .unwrap();
    assert_eq!(bed.docker.creations(&container_name("app-test", "web")), 0);
    assert!(bed.keys.lock().unwrap().is_empty());
    bed.docker.set_state(
        &api,
        json!({
            "Status": "running", "Running": true, "Health": {"Status": "healthy"}
        }),
    );
    readiness.release();
    tokio::time::timeout(Duration::from_secs(5), install)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn nested_provider_decisions_wait_for_readiness_and_inject_independent_keys() {
    let bed = bed().await;
    let mut outer = transaction(&bed, "app.test", &["x-acme.search"]).await;
    assert!(outer.grant.is_empty());
    let inner = &mut outer.install_together[0].request;
    assert_eq!(inner.grant, ["network.lan"]);
    assert_ne!(inner.digest, outer.digest);
    inner.enabled_permissions = vec!["docker.socket".into()];
    inner.lan_webui = true;
    install_after_provider_ready(&bed, outer).await;

    let api = container_name("app-search", "api");
    let web = container_name("app-test", "web");
    let provider_env = env_of_container(&bed.docker, &api);
    let consumer_env = env_of_container(&bed.docker, &web);
    assert_eq!(provider_env["TOKEN"], "app.search-token");
    assert_eq!(provider_env["SOCKET"], "1");
    assert_eq!(consumer_env["TOKEN"], "consumer-token");
    assert_eq!(
        consumer_env["URL"],
        "http://x-acme.search.wonton.internal:8080"
    );
    {
        let issued = bed.keys.lock().unwrap();
        assert_eq!(
            issued[&(api.clone(), "app.test".into())],
            consumer_env["KEY"]
        );
    }
    assert_ne!(consumer_env["KEY"], consumer_env["TOKEN"]);
    assert_ne!(consumer_env["KEY"], provider_env["TOKEN"]);
    let created = bed.docker.created(&api).unwrap();
    assert!(
        created["HostConfig"]["Mounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|mount| mount["Source"] == "/var/run/docker.sock")
    );
    let port = bed.web_port.to_string();
    assert_eq!(
        created["HostConfig"]["PortBindings"][format!("{port}/tcp")],
        binding(&office().interfaces[0].addresses[0].ip.to_string(), &port)
    );
    assert_eq!(
        stored_secrets(&bed, "app.search").unwrap()["token"],
        b"app.search-token"
    );
    assert_eq!(
        stored_secrets(&bed, "app.test").unwrap()["token"],
        b"consumer-token"
    );
    let route = bed
        .manager
        .capability_route(&id("app.test"), "x-acme.search", &langs(), None)
        .await
        .unwrap();
    assert_eq!(route.provider, id("app.search"));
}

#[tokio::test]
async fn an_inner_optional_grant_does_not_enable_the_option_or_copy_outer_lan_choice() {
    let bed = bed().await;
    let mut outer = transaction(&bed, "app.test", &["x-acme.search"]).await;
    outer.lan_webui = true;
    outer.install_together[0]
        .request
        .grant
        .push("docker.socket".into());
    bed.manager.install_source(&outer).await.unwrap();
    let api = container_name("app-search", "api");
    let created = bed.docker.created(&api).unwrap();
    let mounts = created["HostConfig"]["Mounts"].as_array();
    assert!(!mounts.is_some_and(|mounts| {
        mounts
            .iter()
            .any(|mount| mount["Source"] == "/var/run/docker.sock")
    }));
    assert!(
        created["HostConfig"]["PortBindings"]
            .as_object()
            .is_none_or(serde_json::Map::is_empty)
    );
    assert_eq!(env_of_container(&bed.docker, &api)["SOCKET"], "off");
    assert!(
        !bed.manager
            .installed_detail(&id("app.search"), &langs())
            .unwrap()
            .lan_webui
            .unwrap()
            .enabled
    );
}
