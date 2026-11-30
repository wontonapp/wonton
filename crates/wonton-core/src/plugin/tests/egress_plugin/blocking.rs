//! 出口插件还没就绪（在装、在升级、在卸载、停了）：消费者被挡，原因按等待和失败分开。

use super::*;

#[tokio::test]
async fn a_provider_that_is_still_being_installed_blocks_with_a_waiting_reason() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    let langs = Languages::default();
    m.set_egress_proxy(update(None, true, &[]), langs.clone())
        .await
        .unwrap();
    // 刚选上的出网插件自己也在装：容器还没建，插件状态是安装中。
    let id = PluginId::parse("app.proxy").unwrap();
    m.plugins.write().unwrap().get_mut(&id).unwrap().status = PluginStatus::Installing;
    m.engine
        .remove_container("wonton-app-proxy--proxy")
        .await
        .unwrap();
    m.probe_egress(&langs).await.unwrap();
    let found = m.egress_problem().unwrap();
    assert_eq!(found.reason, EgressFailure::Waiting);
    assert!(found.message.contains("Test"), "{}", found.message);
    assert!(
        found.message.contains("being installed"),
        "{}",
        found.message
    );
    // 壳按类别换标题：等待要有自己的类别，别落到“代理用不了”。
    let app = consumer("app.out");
    let grants = PluginPackage::parse(&app, &super::langs())
        .unwrap()
        .manifest
        .permissions;
    assert_eq!(
        m.install(&app, &grants, super::langs())
            .await
            .unwrap_err()
            .kind(),
        "egress_proxy_waiting"
    );
    assert_consumer_blocked(&m, &langs).await;
}

/// 出口插件在换版本时不是坏：等它换完，别按代理坏了报。
#[tokio::test]
async fn a_provider_that_is_upgrading_still_blocks_but_as_waiting() {
    before_status(PluginStatus::Upgrading, "being upgraded").await;
}

/// 出口插件在卸载时不是坏：等它走完，别按代理坏了报。
#[tokio::test]
async fn a_provider_that_is_uninstalling_still_blocks_but_as_waiting() {
    before_status(PluginStatus::Uninstalling, "being uninstalled").await;
}

/// 把出口插件摆到 `status`、核对一次，断言挡安装且说清在等它。
async fn before_status(status: PluginStatus, expected: &str) {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    let langs = Languages::default();
    m.set_egress_proxy(update(None, true, &[]), langs.clone())
        .await
        .unwrap();
    let id = PluginId::parse("app.proxy").unwrap();
    m.plugins.write().unwrap().get_mut(&id).unwrap().status = status;
    m.probe_egress(&langs).await.unwrap();
    let found = m.egress_problem().unwrap();
    assert_eq!(found.reason, EgressFailure::Waiting);
    assert!(found.message.contains("Test"), "{}", found.message);
    assert!(found.message.contains(expected), "{}", found.message);
    assert_consumer_blocked(&m, &langs).await;
}

#[tokio::test]
async fn a_provider_that_stopped_running_names_the_page_to_look_at() {
    let (docker, engine) = FakeDocker::start().await;
    add_default_bridge(&docker);
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir).with_lan(lan()));
    install(&m, &proxy_app("app.proxy")).await;
    let langs = Languages::default();
    m.set_egress_proxy(update(None, true, &[]), langs.clone())
        .await
        .unwrap();
    let id = PluginId::parse("app.proxy").unwrap();
    m.plugins.write().unwrap().get_mut(&id).unwrap().status = PluginStatus::Degraded {
        reason: "启动失败".to_owned(),
    };
    docker.set_state(
        "wonton-app-proxy--proxy",
        json!({"Status": "exited", "Running": false, "ExitCode": 1}),
    );
    m.probe_egress(&langs).await.unwrap();
    let found = m.egress_problem().unwrap();
    assert_eq!(found.reason, EgressFailure::ProxyUnreachable);
    assert!(found.message.contains("cannot serve"), "{}", found.message);
    assert!(found.message.contains("exited"), "{}", found.message);
    assert!(found.message.contains("exit code 1"), "{}", found.message);
    assert!(found.message.contains("logs"), "{}", found.message);
    // 真坏了是失败，不是等待。
    let app = consumer("app.out");
    let grants = PluginPackage::parse(&app, &super::langs())
        .unwrap()
        .manifest
        .permissions;
    assert_eq!(
        m.install(&app, &grants, super::langs())
            .await
            .unwrap_err()
            .kind(),
        "egress_proxy_unavailable"
    );
    assert_consumer_blocked(&m, &langs).await;
}
