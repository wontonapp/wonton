//! 主人改默认只牵动跟随者，不覆盖使用方显式选择的提供方。

use super::super::super::fake_docker::FakeDocker;
use super::super::lan::granted;
use super::super::langs;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn owner_default_change_connects_followers_but_preserves_explicit_consumer_choice() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    for plugin in ["app.first", "app.second"] {
        let source = high_privilege_provider(plugin);
        manager
            .install(&source, &granted(&source), langs())
            .await
            .unwrap();
    }
    manager
        .install(&consumer("wants", "x-acme.agent"), &[], langs())
        .await
        .unwrap();
    let pinned = consumer("wants", "x-acme.agent").replace("id: app.test", "id: app.pinned");
    manager.install(&pinned, &[], langs()).await.unwrap();
    manager
        .set_consumer_capability(
            &id("app.pinned"),
            wonton_protocol::ConsumerCapabilityChoice {
                capability: "x-acme.agent".into(),
                provider: Some("app.first".into()),
            },
            &langs(),
        )
        .await
        .unwrap();
    manager
        .set_capability_default("x-acme.agent", &id("app.second"), &langs())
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
    assert_eq!(
        manager
            .capability_route(&id("app.pinned"), "x-acme.agent", &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.first")
    );
    manager
        .set_consumer_capability(
            &id("app.pinned"),
            wonton_protocol::ConsumerCapabilityChoice {
                capability: "x-acme.agent".into(),
                provider: None,
            },
            &langs(),
        )
        .await
        .unwrap();
    assert_eq!(
        manager
            .capability_route(&id("app.pinned"), "x-acme.agent", &langs(), None)
            .await
            .unwrap()
            .provider,
        id("app.second")
    );
}
