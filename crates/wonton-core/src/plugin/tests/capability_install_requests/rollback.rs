use super::*;

#[tokio::test]
async fn a_failed_consumer_rolls_back_all_new_providers_but_preserves_existing_connections() {
    let bed = bed().await;
    install_existing_search(&bed).await;
    let outer = transaction(
        &bed,
        "app.test",
        &["x-acme.search", "x-acme.ledger", "x-acme.catalog"],
    )
    .await;
    let before = connections(&bed);
    let keys = bed.keys.lock().unwrap().clone();
    let secrets = stored_secrets(&bed, "app.search");
    let containers = bed.docker.containers();
    let networks = bed.docker.networks();
    let api = container_name("app-search", "api");
    let creations = bed.docker.creations(&api);
    bed.docker.set_start_state(
        &container_name("app-test", "web"),
        json!({
            "Status": "exited", "Running": false, "ExitCode": 23
        }),
    );
    bed.manager.install_source(&outer).await.unwrap_err();
    for (plugin, service) in [
        ("app.ledger", "api"),
        ("app.catalog", "api"),
        ("app.test", "web"),
    ] {
        assert_eq!(
            bed.docker
                .creations(&container_name(&id(plugin).slug(), service)),
            1
        );
        assert!(!bed.manager.is_installed(&id(plugin)), "{plugin}");
        let failed = bed.manager.installed_plugin(&id(plugin), &langs()).unwrap();
        let failure = serde_json::to_value(failed).unwrap()["install_failure"].clone();
        assert_eq!(failure["failed_plugin_id"], "app.test");
        assert_eq!(failure["kind"], "unhealthy");
        assert_eq!(failure["cleanup_errors"], json!([]));
        assert_eq!(stored_secrets(&bed, plugin), None, "{plugin}");
        assert!(
            !bed.data
                .path()
                .join("apps")
                .join(id(plugin).slug())
                .exists()
        );
    }
    assert_eq!(bed.docker.containers(), containers);
    assert_eq!(bed.docker.networks(), networks);
    assert!(bed.docker.volumes().is_empty());
    assert_eq!(bed.docker.creations(&api), creations);
    assert_eq!(stored_secrets(&bed, "app.search"), secrets);
    assert_eq!(*bed.keys.lock().unwrap(), keys);
    assert_eq!(connections(&bed), before);
    let route = bed
        .manager
        .capability_route(&id("app.kept"), "x-acme.search", &langs(), None)
        .await
        .unwrap();
    assert_eq!(route.provider, id("app.search"));
}

#[tokio::test]
async fn a_provider_that_fails_readiness_rolls_back_before_creating_the_consumer() {
    let bed = bed().await;
    let outer = transaction(&bed, "app.test", &["x-acme.search", "x-acme.ledger"]).await;
    bed.docker.set_start_state(
        &container_name("app-ledger", "api"),
        json!({
            "Status": "exited", "Running": false, "ExitCode": 29
        }),
    );
    bed.manager.install_source(&outer).await.unwrap_err();
    assert_eq!(
        bed.docker.creations(&container_name("app-search", "api")),
        1
    );
    assert_eq!(
        bed.docker.creations(&container_name("app-ledger", "api")),
        1
    );
    assert_eq!(bed.docker.creations(&container_name("app-test", "web")), 0);
    for plugin in ["app.search", "app.ledger"] {
        let failed = bed.manager.installed_plugin(&id(plugin), &langs()).unwrap();
        let failure = serde_json::to_value(failed).unwrap()["install_failure"].clone();
        assert_eq!(failure["failed_plugin_id"], "app.ledger");
        assert_eq!(failure["kind"], "unhealthy");
    }
    let failed = bed
        .manager
        .installed_plugin(&id("app.test"), &langs())
        .unwrap();
    let failure = failed.install_failure.unwrap();
    assert_eq!(failure.failed_plugin_id, "app.ledger");
    assert!(failure.retryable);
    assert!(bed.docker.containers().is_empty());
    assert_eq!(bed.docker.networks(), ["bridge"]);
    assert!(bed.docker.volumes().is_empty());
    assert!(bed.keys.lock().unwrap().is_empty());
    for plugin in ["app.search", "app.ledger", "app.test"] {
        assert_eq!(stored_secrets(&bed, plugin), None);
    }
    assert_eq!(connections(&bed)["connections"], json!([]));
    assert!(
        bed.manager
            .capability_settings(&langs())
            .unwrap()
            .capabilities
            .is_empty()
    );
    bed.docker.set_start_state(
        &container_name("app-ledger", "api"),
        json!({"Status": "running", "Running": true, "Health": {"Status": "healthy"}}),
    );
    bed.manager
        .retry_failed_install(id("app.test"))
        .await
        .unwrap();
    for plugin in ["app.search", "app.ledger", "app.test"] {
        let installed = bed.manager.installed_plugin(&id(plugin), &langs()).unwrap();
        assert!(matches!(
            installed.status,
            wonton_protocol::PluginState::Running { .. }
        ));
        assert!(installed.install_failure.is_none());
        let expected = if plugin == "app.test" {
            "consumer-token".to_owned()
        } else {
            format!("{plugin}-token")
        };
        assert_eq!(
            stored_secrets(&bed, plugin).unwrap()["token"],
            expected.as_bytes()
        );
    }
}

#[tokio::test]
async fn a_failed_transaction_restores_retained_secrets_and_data_for_every_layer() {
    let bed = bed().await;
    let outer = transaction(&bed, "app.test", &["x-acme.search"]).await;
    let mut retained = Vec::new();
    for plugin in ["app.search", "app.test"] {
        let values = [(
            "token".to_owned(),
            format!("retained-{plugin}").into_bytes(),
        )]
        .into();
        bed.manager
            .store
            .secrets()
            .save(&id(plugin), &values)
            .unwrap();
        let path = bed.data.path().join("apps").join(id(plugin).slug());
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("owner-data"), plugin).unwrap();
        retained.push((plugin, values, path));
    }
    bed.docker.set_start_state(
        &container_name("app-test", "web"),
        json!({
            "Status": "exited", "Running": false, "ExitCode": 31
        }),
    );
    bed.manager.install_source(&outer).await.unwrap_err();
    for plugin in ["app.search", "app.test"] {
        let failed = bed.manager.installed_plugin(&id(plugin), &langs()).unwrap();
        let failure = serde_json::to_value(failed).unwrap()["install_failure"].clone();
        assert_eq!(failure["failed_plugin_id"], "app.test");
        assert_eq!(failure["kind"], "unhealthy");
    }
    assert!(bed.docker.containers().is_empty());
    assert_eq!(bed.docker.networks(), ["bridge"]);
    assert!(bed.keys.lock().unwrap().is_empty());
    for (plugin, values, path) in retained {
        assert_eq!(stored_secrets(&bed, plugin), Some(values));
        assert_eq!(fs::read_to_string(path.join("owner-data")).unwrap(), plugin);
    }
    assert_eq!(connections(&bed)["connections"], json!([]));
}
