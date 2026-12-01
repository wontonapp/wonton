//! 卸掉默认提供方后，必需的使用方改连替代提供方。

use wonton_protocol::{PluginHintCategory, PluginState};

use super::super::super::fake_docker::FakeDocker;
use super::super::super::names::container_name;
use super::super::manager::manager_with;
use super::super::{env_of_container, langs};
use super::common::*;

#[tokio::test]
async fn removing_the_default_provider_reroutes_a_required_consumer_to_the_alternative() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    for plugin in ["app.search-one", "app.search-two"] {
        manager
            .install(&provider(plugin, "x-acme.search", ""), &[], langs())
            .await
            .unwrap();
    }
    manager
        .install(&consumer("requires", "x-acme.search"), &[], langs())
        .await
        .unwrap();
    assert_eq!(
        manager
            .capability_route(&id("app.test"), "x-acme.search", &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.search-one")
    );
    manager
        .uninstall(&id("app.search-one"), false, &langs())
        .await
        .unwrap();
    assert!(!manager.is_installed(&id("app.search-one")));
    assert_eq!(
        manager
            .capability_route(&id("app.test"), "x-acme.search", &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.search-two")
    );
    let settings = manager.capability_settings(&langs()).unwrap();
    assert_eq!(settings.capabilities.len(), 1);
    assert_eq!(settings.capabilities[0].default_provider, "app.search-two");
    assert_eq!(
        env_of_container(&docker, &container_name("app-test", "web"))["URL"],
        "http://x-acme.search.wonton.internal:8080"
    );
    let detail = manager
        .judged_detail(&id("app.test"), &langs())
        .await
        .unwrap();
    assert!(matches!(
        detail.installed.unwrap().status,
        PluginState::Running { .. }
    ));
    assert!(!detail.hints.iter().any(|hint| {
        matches!(
            hint.category,
            PluginHintCategory::DependencyStopped | PluginHintCategory::ProviderNotConnected
        )
    }));
}
