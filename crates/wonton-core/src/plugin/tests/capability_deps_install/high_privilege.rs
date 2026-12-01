//! 高权限提供方：无关卸载不补发授权，换提供方要确认，重装不继承授权。

use super::super::super::fake_docker::FakeDocker;
use super::super::lan::granted;
use super::super::langs;
use super::super::manager::manager_with;
use super::super::package;
use super::common::*;

#[tokio::test]
async fn unrelated_removal_cannot_grant_a_late_high_privilege_connection() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    manager
        .install(&consumer("wants", "x-acme.agent"), &[], langs())
        .await
        .unwrap();
    let source = high_privilege_provider("app.agent");
    manager
        .install(&source, &granted(&source), langs())
        .await
        .unwrap();
    let unrelated = package("  app:\n    image: nginx\n", "  permissions: []\n")
        .replace("id: app.test", "id: app.unrelated");
    manager.install(&unrelated, &[], langs()).await.unwrap();
    manager
        .uninstall(&id("app.unrelated"), false, &langs())
        .await
        .unwrap();
    assert!(matches!(
        manager
            .capability_route(&id("app.test"), "x-acme.agent", &langs(), None)
            .await,
        Err(super::super::dependencies::CapabilityAccessError::Denied)
    ));
    manager
        .set_capability_default("x-acme.agent", &id("app.agent"), &langs())
        .await
        .unwrap();
    assert!(
        manager
            .capability_route(&id("app.test"), "x-acme.agent", &langs(), None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn owner_provider_removal_confirms_high_privilege_replacement_but_reinstall_does_not_inherit_it()
 {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    let first = high_privilege_provider("app.first");
    manager
        .install(&first, &granted(&first), langs())
        .await
        .unwrap();
    manager
        .install(&consumer("requires", "x-acme.agent"), &[], langs())
        .await
        .unwrap();
    let second = high_privilege_provider("app.second");
    manager
        .install(&second, &granted(&second), langs())
        .await
        .unwrap();
    manager
        .uninstall(&id("app.first"), false, &langs())
        .await
        .unwrap();
    assert_eq!(
        manager
            .capability_route(&id("app.test"), "x-acme.agent", &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.second")
    );
    manager
        .uninstall(&id("app.test"), false, &langs())
        .await
        .unwrap();
    manager
        .install(&consumer("wants", "x-acme.agent"), &[], langs())
        .await
        .unwrap();
    manager
        .uninstall(&id("app.second"), false, &langs())
        .await
        .unwrap();
    manager
        .install(&first, &granted(&first), langs())
        .await
        .unwrap();
    assert!(matches!(
        manager
            .capability_route(&id("app.test"), "x-acme.agent", &langs(), None)
            .await,
        Err(super::super::dependencies::CapabilityAccessError::Denied)
    ));
}
