//! 升级失败的回滚：撤掉新发的依赖密钥和刚建的连接，保留原有的；升级成功撤掉不再声明的依赖。

use super::*;

fn credential_provider(capabilities: &[&str]) -> String {
    let declarations: String = capabilities.iter().map(|capability| {
        format!("    {capability}:\n      service: api\n      port: 8080\n      credentials:\n        issue: [credentials, issue, '{{name}}']\n        revoke: [credentials, revoke, '{{name}}']\n")
    }).collect();
    super::super::super::package(
        "  api:\n    image: provider:1\n",
        &format!("  permissions: []\n  provides:\n{declarations}"),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
    .replace("id: app.test", "id: app.provider")
}

fn credential_keys(docker: &FakeDocker) -> Arc<Mutex<BTreeMap<String, String>>> {
    let keys = Arc::new(Mutex::new(BTreeMap::new()));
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
    keys
}

#[tokio::test]
async fn a_failed_upgrade_revokes_new_dependency_keys_and_connection_approval() {
    let (github, docker, m, _dir) = with_github(false).await;
    let keys = credential_keys(&docker);
    m.install(
        &credential_provider(&["x-acme.search"]),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(&github, &hello("1.0.0", "", "  permissions: []\n"));
    install(&m, SOURCE).await;
    release(
        &github,
        &hello(
            "1.1.0",
            "",
            "  permissions: []\n  requires: [x-acme.search]\n",
        ),
    );
    docker.fail_pulls(Some("offline"));
    assert!(upgrade(&m).await.is_err());
    assert!(keys.lock().unwrap().is_empty());
    assert_eq!(version(&m), "1.0.0");
    assert!(matches!(
        m.capability_route(&id(), "x-acme.search", &zh(), None)
            .await,
        Err(CapabilityAccessError::Denied)
    ));
    docker.fail_pulls(None);
    upgrade(&m).await.unwrap();
    assert_eq!(keys.lock().unwrap().len(), 1);
    assert!(
        m.capability_route(&id(), "x-acme.search", &zh(), None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_failed_consumer_upgrade_preserves_existing_dependency_keys() {
    let (github, docker, m, _dir) = with_github(false).await;
    let keys = credential_keys(&docker);
    m.install(
        &credential_provider(&["x-acme.search"]),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(
        &github,
        &hello(
            "1.0.0",
            "",
            "  permissions: []\n  requires: [x-acme.search]\n",
        ),
    );
    install(&m, SOURCE).await;
    let before = keys.lock().unwrap().clone();
    release(
        &github,
        &hello(
            "1.1.0",
            "",
            "  permissions: []\n  requires: [x-acme.search]\n",
        ),
    );
    docker.fail_pulls(Some("offline"));
    assert!(upgrade(&m).await.is_err());
    assert_eq!(*keys.lock().unwrap(), before);
    assert_eq!(version(&m), "1.0.0");
    assert!(
        m.capability_route(&id(), "x-acme.search", &zh(), None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn partial_dependency_preparation_failure_revokes_the_connection_already_added() {
    let (github, docker, m, _dir) = with_github(false).await;
    let keys = credential_keys(&docker);
    m.install(
        &credential_provider(&["x-acme.search"]),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(&github, &hello("1.0.0", "", "  permissions: []\n"));
    install(&m, SOURCE).await;
    release(
        &github,
        &hello(
            "1.1.0",
            "",
            "  permissions: []\n  requires: [x-acme.search, x-acme.agent]\n",
        ),
    );
    assert!(upgrade(&m).await.is_err());
    assert!(keys.lock().unwrap().is_empty());
    assert_eq!(version(&m), "1.0.0");
    assert!(matches!(
        m.capability_route(&id(), "x-acme.search", &zh(), None)
            .await,
        Err(CapabilityAccessError::Denied)
    ));
    assert!(
        docker
            .execs()
            .iter()
            .any(|exec| exec.cmd.get(1).is_some_and(|action| action == "revoke"))
    );
}

#[tokio::test]
async fn a_successful_consumer_upgrade_revokes_a_dependency_it_no_longer_declares() {
    let (github, docker, m, _dir) = with_github(false).await;
    let keys = credential_keys(&docker);
    m.install(
        &credential_provider(&["x-acme.search"]),
        &[],
        super::super::langs(),
    )
    .await
    .unwrap();
    release(
        &github,
        &hello(
            "1.0.0",
            "",
            "  permissions: []\n  requires: [x-acme.search]\n",
        ),
    );
    install(&m, SOURCE).await;
    assert_eq!(keys.lock().unwrap().len(), 1);
    release(&github, &hello("1.1.0", "", "  permissions: []\n"));
    upgrade(&m).await.unwrap();
    assert_eq!(version(&m), "1.1.0");
    assert!(keys.lock().unwrap().is_empty());
    assert!(matches!(
        m.capability_route(&id(), "x-acme.search", &zh(), None)
            .await,
        Err(CapabilityAccessError::Denied)
    ));
}
