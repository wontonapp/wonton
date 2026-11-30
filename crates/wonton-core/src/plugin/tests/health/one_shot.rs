//! 一次性服务的状态：正常退出是正常的，异常退出标为异常，且不许配重启策略、不许没人等就不跑完。

use super::*;

#[tokio::test]
async fn an_exited_one_shot_service_is_normal_after_install_and_restart() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let init = container_name("app-test", "init");
    docker.set_state(&init, exited(0));
    let m = manager_with(engine.clone(), &dir);
    let view = m
        .install(&with_init(""), &[], super::langs())
        .await
        .unwrap();
    assert_eq!(
        (view.status, view.health),
        (PluginStatus::Running, Some(Health::Healthy))
    );

    let restarted = manager_with(engine.clone(), &dir);
    restarted.restore().await.unwrap();
    assert_eq!(
        only(restarted.list()),
        (PluginStatus::Running, Some(Health::Healthy))
    );

    // 一次性服务没有以 0 退出：如实标为异常。
    docker.set_state(&init, exited(1));
    let failed = manager_with(engine, &dir);
    failed.restore().await.unwrap();
    let (status, health) = only(failed.list());
    assert!(
        matches!(status, PluginStatus::Degraded { .. }),
        "{status:?}"
    );
    assert_eq!(health, None);
}

#[tokio::test]
async fn services_without_a_healthcheck_are_running_with_health_unknown() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    docker.set_state(&container_name("app-test", "init"), exited(0));
    let app = container_name("app-test", "app");
    docker.set_state(&app, json!({"Status": "running", "Running": true}));
    let m = manager_with(engine.clone(), &dir);
    let view = m
        .install(&with_init(""), &[], super::langs())
        .await
        .unwrap();
    assert_eq!(
        (view.status, view.health),
        (PluginStatus::Running, Some(Health::Unknown))
    );
    let restarted = manager_with(engine.clone(), &dir);
    restarted.restore().await.unwrap();
    assert_eq!(
        only(restarted.list()),
        (PluginStatus::Running, Some(Health::Unknown))
    );

    // 健康检查还没通过（核心比插件先起来）也只能说在运行；检查失败则是异常。
    let starting = json!({"Status": "running", "Running": true, "Health": {"Status": "starting"}});
    docker.set_state(&app, starting);
    let early = manager_with(engine.clone(), &dir);
    early.restore().await.unwrap();
    assert_eq!(
        only(early.list()),
        (PluginStatus::Running, Some(Health::Unknown))
    );
    let unhealthy =
        json!({"Status": "running", "Running": true, "Health": {"Status": "unhealthy"}});
    docker.set_state(&app, unhealthy);
    let sick = manager_with(engine, &dir);
    sick.restore().await.unwrap();
    assert!(matches!(only(sick.list()).0, PluginStatus::Degraded { .. }));
}

#[test]
fn one_shot_services_must_not_be_restarted() {
    for restart in ["", "    restart: always\n", "    restart: unless-stopped\n"] {
        let compose = with_init("").replace("    restart: 'no'\n", restart);
        let err = dry_run(
            &PluginPackage::parse(&compose, &super::langs()).unwrap(),
            &super::langs(),
        )
        .unwrap_err();
        assert!(
            matches!(&err, RenderError::Service { service, .. } if service == "init"),
            "{restart}: {err}"
        );
    }
    let plan = dry_run(
        &PluginPackage::parse(&with_init(""), &super::langs()).unwrap(),
        &super::langs(),
    )
    .unwrap();
    let one_shot: Vec<(&str, bool)> = plan
        .containers
        .iter()
        .map(|c| (c.service.as_str(), c.one_shot))
        .collect();
    assert_eq!(one_shot, [("init", true), ("app", false)]);
}

#[tokio::test]
async fn a_one_shot_service_nobody_depends_on_still_has_to_finish() {
    let compose = package(
        "  app:\n    image: nginx\n  provision:\n    image: busybox\n    restart: 'no'\n    \
         depends_on:\n      app: {condition: service_started}",
        "  permissions: []",
    );
    let plan = dry_run(
        &PluginPackage::parse(&compose, &super::langs()).unwrap(),
        &super::langs(),
    )
    .unwrap();
    let one_shot: Vec<(&str, bool)> = plan
        .containers
        .iter()
        .map(|c| (c.service.as_str(), c.one_shot))
        .collect();
    assert_eq!(one_shot, [("app", false), ("provision", true)]);

    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let provision = container_name("app-test", "provision");
    docker.set_state(&provision, exited(1));
    let m = manager_with(engine, &dir);
    assert!(
        m.install(&compose, &[], super::langs()).await.is_err(),
        "收尾失败就是没装好"
    );
    docker.set_state(&provision, exited(0));
    let view = m.install(&compose, &[], super::langs()).await.unwrap();
    assert_eq!(view.status, PluginStatus::Running);
}
