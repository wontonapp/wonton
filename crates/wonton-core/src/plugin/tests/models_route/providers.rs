//! 提供方（系统或应用）的安装、下发使用方和卸载；网关停了也不挡卸载。

use super::*;

#[tokio::test]
async fn a_system_provider_installs_with_the_user_path_and_can_be_uninstalled() {
    let bed = bed_with(None).await;
    let keys = Keys::default();
    bed.docker.on_exec(credential_script(keys.clone()));
    let port = gateway_with_route(keys.clone(), Arc::new(Mutex::new(RouteReply::default()))).await;
    let provider = provider(port, "system");
    let provider_id = provider.manifest.id.clone();
    bed.manager
        .install(&provider.source, &[], langs())
        .await
        .unwrap();
    bed.install_consumer().await;
    let env = env_of_container(&bed.docker, &container_name("app-test", "web"));
    assert_eq!(env["BASE"], "http://models.wonton.internal:8080/v1");
    assert_eq!(env["MODEL"], "group/default");
    assert_eq!(keys.lock().unwrap()["app.test"], env["KEY"]);

    bed.manager
        .uninstall(&Bed::consumer_id(), false, &langs())
        .await
        .unwrap();
    bed.manager
        .uninstall(&provider_id, false, &langs())
        .await
        .unwrap();
    assert!(bed.manager.list().is_empty());
}

#[tokio::test]
async fn an_app_provider_installs_through_the_manager_and_serves_consumers() {
    let bed = bed_with(None).await;
    let keys = Keys::default();
    bed.docker.on_exec(credential_script(keys.clone()));
    let port = gateway_with_route(keys.clone(), Arc::new(Mutex::new(RouteReply::default()))).await;
    let provider = provider(port, "app");
    let provider_id = provider.manifest.id.clone();
    bed.manager
        .install(&provider.source, &[], langs())
        .await
        .unwrap();
    bed.install_consumer().await;
    let env = env_of_container(&bed.docker, &container_name("app-test", "web"));
    assert_eq!(env["BASE"], "http://models.wonton.internal:8080/v1");
    assert_eq!(env["MODEL"], "group/default");
    assert_eq!(keys.lock().unwrap()["app.test"], env["KEY"]);

    bed.manager
        .uninstall(&Bed::consumer_id(), false, &langs())
        .await
        .unwrap();
    bed.manager
        .uninstall(&provider_id, false, &langs())
        .await
        .unwrap();
    assert!(bed.manager.list().is_empty());
}

#[tokio::test]
async fn uninstalling_a_consumer_does_not_wait_for_a_stopped_gateway() {
    let bed = bed_with(None).await;
    let keys = Keys::default();
    bed.docker.on_exec(credential_script(keys.clone()));
    let port = gateway_with_route(keys.clone(), Arc::new(Mutex::new(RouteReply::default()))).await;
    let provider = provider(port, "app");
    let provider_id = provider.manifest.id.clone();
    bed.manager
        .install(&provider.source, &[], langs())
        .await
        .unwrap();
    bed.install_consumer().await;
    bed.manager.set(&provider_id, PluginStatus::Stopped, None);

    bed.manager
        .uninstall(&Bed::consumer_id(), false, &langs())
        .await
        .unwrap();
    assert!(keys.lock().unwrap().contains_key("app.test"));
    assert!(
        bed.manager
            .store
            .model_keys()
            .load(&Bed::consumer_id())
            .unwrap()
            .revoke_pending
    );

    bed.manager.set(&provider_id, PluginStatus::Running, None);
    assert!(bed.manager.models_route().is_some());
    assert_eq!(bed.manager.store.model_keys().all().unwrap().len(), 1);
    let failures = bed.manager.reconcile_models().await;
    assert!(failures.is_empty(), "{failures:?}");
    assert!(!keys.lock().unwrap().contains_key("app.test"));
}
