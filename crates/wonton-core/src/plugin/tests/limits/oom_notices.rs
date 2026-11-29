//! OOM 通知：只认本实例的容器，共享 slice 说总量可能不够，24 小时后过期，放宽上限清掉。

use super::*;

#[tokio::test]
async fn an_oom_event_adds_a_notice_and_another_instances_container_is_ignored() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    manager.spawn_oom_watch();

    let notices = wait_for_notice(&docker, &manager, &id, &container_name("app-test", "web")).await;
    let en = Languages::from_header(Some("en"));
    let limit = crate::l10n::text(
        &en,
        "plugin-install-oom-limit-service",
        &[("size", "8 GB".into())],
    );
    let expected = crate::l10n::text(
        &en,
        "plugin-install-oom-notice",
        &[("service", "web".into()), ("limit", limit.into())],
    );
    assert_eq!(notices, [expected.as_str()], "{notices:?}");

    // 别的实例的容器：inspect 得到，但标签的实例名对不上，忽略。
    docker.add_container("wonton-other--web", "app.other");
    docker.emit_oom("wonton-other--web");
    // 没有插件标签的容器：同样忽略。
    docker.add_container("stray", "");
    docker.emit_oom("stray");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let view = manager.installed_plugin(&id, &Default::default()).unwrap();
    assert_eq!(view.notices.len(), 1, "{:?}", view.notices);
}

#[tokio::test]
async fn an_oom_in_the_shared_slice_says_the_total_may_be_what_ran_out() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(
        manager_with(engine, &dir)
            .with_host(host.paths())
            .with_plugin_slice(Some("wonton_plugins.slice".to_owned())),
    );
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    manager.spawn_oom_watch();

    let notices = wait_for_notice(&docker, &manager, &id, &container_name("app-test", "web")).await;

    assert_eq!(
        notices,
        [crate::l10n::text(
            &Languages::from_header(Some("en")),
            "plugin-install-oom-notice",
            &[
                ("service", "web".into()),
                (
                    "limit",
                    crate::l10n::text(
                        &Languages::from_header(Some("en")),
                        "plugin-install-oom-limit-both",
                        &[("size", "8 GB".into())]
                    )
                    .into()
                ),
            ],
        )
        .as_str()],
        "{notices:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn oom_notices_expire_after_24h() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    manager.spawn_oom_watch();
    let notices = wait_for_notice(&docker, &manager, &id, &container_name("app-test", "web")).await;
    assert!(!notices.is_empty());

    tokio::time::advance(Duration::from_secs(25 * 60 * 60)).await;
    let view = manager.installed_plugin(&id, &Default::default()).unwrap();
    assert!(view.notices.is_empty(), "{:?}", view.notices);
}

#[tokio::test]
async fn raising_the_limit_clears_the_oom_notice() {
    let host = FakeHost::empty();
    host.memory_total_kib(10 * 1024 * 1024);
    let (docker, manager, _dir) = manager_on(&host).await;
    let manager = Arc::new(manager);
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(&plugin("", ""), &[], super::langs())
        .await
        .unwrap();
    manager.spawn_oom_watch();
    assert!(
        !wait_for_notice(&docker, &manager, &id, &container_name("app-test", "web"))
            .await
            .is_empty()
    );

    manager
        .set_limits(id.clone(), memory_only(16 * GIB as u64), Default::default())
        .await
        .unwrap();
    let view = manager.installed_plugin(&id, &Default::default()).unwrap();
    assert!(view.notices.is_empty(), "{:?}", view.notices);
}
