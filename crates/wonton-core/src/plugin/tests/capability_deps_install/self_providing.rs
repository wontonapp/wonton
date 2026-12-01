//! 既提供也使用同一能力的插件不连自己；唯一的外部提供方被要求时卸不掉。

use super::super::super::fake_docker::FakeDocker;
use super::super::super::names::container_name;
use super::super::manager::manager_with;
use super::super::{env_of_container, langs, message};
use super::common::*;

#[tokio::test]
async fn a_self_providing_plugin_never_connects_to_itself_and_requires_another_provider() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);

    // 只装 P（provides + requires 同一个能力）：缺别的提供方，装不上，也没建容器。
    let alone = self_providing_plugin("app.p", "requires");
    let error = manager.install(&alone, &[], langs()).await.unwrap_err();
    assert_eq!(error.kind(), "conflict");
    // 原因不是普通的缺提供方：要的是另一个提供方（不是文案断言，只断言两种原因分得开）。
    assert_ne!(
        error.to_string(),
        message(
            "plugin-capability-missing",
            &[("capability", "x-acme.relay")]
        )
    );
    assert!(docker.containers().is_empty());
    assert!(docker.writes().is_empty());
    assert!(docker.execs().is_empty());
    let failed = manager.installed_plugin(&id("app.p"), &langs()).unwrap();
    assert_eq!(
        serde_json::to_value(failed).unwrap()["install_failure"]["kind"],
        "conflict"
    );

    // 先装 Q（provides + wants）：wants 只剩自己，照装、不连。
    manager
        .install(&self_providing_plugin("app.q", "wants"), &[], langs())
        .await
        .unwrap();
    assert!(no_self_connections(dir.path()));
    assert!(matches!(
        manager
            .capability_route(&id("app.q"), "x-acme.relay", &langs(), None)
            .await,
        Err(super::super::dependencies::CapabilityAccessError::Unavailable(_))
    ));

    // 再装 P（provides + requires）：P 连到 Q，不报环。
    manager
        .install(&self_providing_plugin("app.p", "requires"), &[], langs())
        .await
        .unwrap();
    let route = manager
        .capability_route(&id("app.p"), "x-acme.relay", &langs(), None)
        .await
        .unwrap();
    assert_eq!(route.provider, id("app.q"));
    let env = env_of_container(&docker, &container_name("app-p", "api"));
    assert_eq!(env["URL"], "http://x-acme.relay.wonton.internal:8080");

    // Q 的 wants 连的是别的提供方，不是自己。
    assert!(no_self_connections(dir.path()));
    manager
        .set_capability_default("x-acme.relay", &id("app.p"), &langs())
        .await
        .unwrap();
    let route = manager
        .capability_route(&id("app.q"), "x-acme.relay", &langs(), None)
        .await
        .unwrap();
    assert_eq!(route.provider, id("app.p"));
    assert!(no_self_connections(dir.path()));
}

#[tokio::test]
async fn removing_the_only_other_provider_of_a_self_provided_capability_is_blocked_while_required()
{
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    manager
        .install(&self_providing_plugin("app.q", "wants"), &[], langs())
        .await
        .unwrap();
    manager
        .install(&self_providing_plugin("app.p", "requires"), &[], langs())
        .await
        .unwrap();
    // 卸 Q 时 P 的 requires 没有替代（P 自己提供不算），拦下。
    let error = manager
        .uninstall(&id("app.q"), false, &langs())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "in_use");
    assert!(
        manager.installed_plugin(&id("app.q"), &langs()).is_some(),
        "被拦下的卸载不能动到 Q"
    );
}
