//! 提供方发放使用方密钥；有人在用时卸不掉，被拦下的卸载保留已发密钥。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use wonton_protocol::PluginState;

use super::super::super::InstallError;
use super::super::super::fake_docker::FakeDocker;
use super::super::super::names::container_name;
use super::super::manager::manager_with;
use super::super::{env_of_container, langs};
use super::common::*;

#[tokio::test]
async fn an_installed_provider_issues_the_consumers_key_and_cannot_be_removed_while_required() {
    let (docker, engine) = FakeDocker::start().await;
    let keys = Arc::new(Mutex::new(BTreeMap::<String, String>::new()));
    let issued = keys.clone();
    docker.on_exec(move |_, argv, stdin| match argv {
        [command, action, name] if command == "credentials" && action == "issue" => {
            issued.lock().unwrap().insert(
                name.clone(),
                String::from_utf8_lossy(stdin).trim().to_owned(),
            );
            (0, String::new())
        }
        _ => (2, String::new()),
    });
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    let source = provider(
        "app.search",
        "x-acme.search",
        "      credentials:\n        issue: [credentials, issue, '{name}']\n        revoke: [credentials, revoke, '{name}']",
    );
    manager.install(&source, &[], langs()).await.unwrap();
    let source = consumer("requires", "x-acme.search").replace(
        "    environment:\n",
        "    environment:\n      KEY: ${WONTON_X_ACME_SEARCH_KEY}\n",
    );
    manager.install(&source, &[], langs()).await.unwrap();
    let env = env_of_container(&docker, &container_name("app-test", "web"));
    assert_eq!(env["URL"], "http://x-acme.search.wonton.internal:8080");
    assert!(!env["KEY"].is_empty());
    assert_eq!(keys.lock().unwrap()["app.test"], env["KEY"]);
    let route = manager
        .capability_route(&id("app.test"), "x-acme.search", &langs(), None)
        .await
        .unwrap();
    assert_eq!(route.provider, id("app.search"));

    let writes = docker.writes();
    let execs = docker.execs().len();
    let error = manager
        .uninstall(&id("app.search"), true, &langs())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "in_use");
    let InstallError::InUse { plugins, .. } = error else {
        panic!("expected dependent plugin ids");
    };
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].id, "app.test");
    assert_eq!(docker.writes(), writes);
    assert_eq!(docker.execs().len(), execs);
    assert!(matches!(
        manager
            .installed_plugin(&id("app.search"), &langs())
            .unwrap()
            .status,
        PluginState::Running { .. }
    ));
    assert_eq!(
        manager
            .capability_route(&id("app.test"), "x-acme.search", &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.search")
    );
}

#[tokio::test]
async fn refused_uninstall_keeps_the_consumers_working_credential() {
    let (docker, engine) = FakeDocker::start().await;
    let keys = Arc::new(Mutex::new(BTreeMap::<String, String>::new()));
    let issued = keys.clone();
    docker.on_exec(move |_, argv, stdin| {
        let mut keys = issued.lock().unwrap();
        match argv {
            [_, action, name] if action == "issue" => {
                keys.insert(
                    name.clone(),
                    String::from_utf8_lossy(stdin).trim().to_owned(),
                );
            }
            [_, action, name] if action == "revoke" => {
                keys.remove(name);
            }
            _ => return (2, String::new()),
        }
        (0, String::new())
    });
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    let capability = "x-acme.search";
    manager.install(
        &provider("app.search", capability, "      credentials:\n        issue: [credentials, issue, '{name}']\n        revoke: [credentials, revoke, '{name}']"),
        &[], langs(),
    ).await.unwrap();
    manager
        .install(&consumer("requires", capability), &[], langs())
        .await
        .unwrap();
    let key = keys.lock().unwrap()["app.test"].clone();
    let writes = docker.writes();
    let execs = docker.execs();
    assert!(manager.lan.begin(&id("app.test")));
    let error = manager
        .uninstall(&id("app.test"), false, &langs())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "conflict");
    manager.lan.end(&id("app.test"));
    assert_eq!(docker.writes(), writes);
    assert_eq!(docker.execs(), execs);
    assert_eq!(keys.lock().unwrap()["app.test"], key);
    assert_eq!(
        manager
            .capability_route(&id("app.test"), capability, &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.search")
    );
    manager
        .uninstall(&id("app.test"), false, &langs())
        .await
        .unwrap();
    assert!(!keys.lock().unwrap().contains_key("app.test"));
}
