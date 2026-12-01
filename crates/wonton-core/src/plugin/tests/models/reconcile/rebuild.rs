//! 重建和旧记录：网关不在时用记下的值注入，缺 `bot_keys` 的旧记录照常读。

use super::*;

#[tokio::test]
pub(crate) async fn a_rebuild_keeps_the_recorded_vars_even_when_the_gateway_is_gone() {
    let (docker, engine) = FakeDocker::start().await;
    let keys = Keys::default();
    let script = keys.clone();
    docker.on_exec(move |_, cmd, stdin| {
        let mut keys = script.lock().unwrap();
        let value = String::from_utf8_lossy(stdin).trim().to_owned();
        match cmd {
            [_, _, action, name] if action == "issue" => {
                keys.entry(name.clone()).or_insert(value);
                (0, String::new())
            }
            [_, _, action, name] if action == "revoke" => {
                keys.remove(name);
                (0, String::new())
            }
            _ => (2, "用法不对".to_owned()),
        }
    });
    let port = fake_gateway(keys).await;
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine, &dir));
    manager
        .install_checked(
            provider(port),
            &[],
            &[],
            false,
            &[],
            Default::default(),
            &super::langs(),
        )
        .await
        .unwrap();
    manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let env = env_of_container(&docker, &container_name("app-test", "web"));

    // 网关不在时重建使用方（改资源上限）：注入记下的变量，不退回空值。
    manager
        .uninstall(
            &PluginId::parse("system.models").unwrap(),
            false,
            &super::langs(),
        )
        .await
        .unwrap();
    let detail = manager
        .set_limits(
            PluginId::parse("app.test").unwrap(),
            wonton_protocol::PluginLimits {
                memory: Some(1024 * 1024 * 1024),
                cpu_percent: None,
            },
            zh(),
        )
        .await
        .unwrap();
    let rebuilt = env_of_container(&docker, &container_name("app-test", "web"));
    assert_eq!(rebuilt["KEY"], env["KEY"], "记下的凭据原样注入");
    assert_eq!(rebuilt["BASE"], env["BASE"]);
    assert_eq!(detail.hints.len(), 1, "网关不在，重建后轻提示照给");
}

#[tokio::test]
pub(crate) async fn a_record_without_bot_keys_still_reads_and_the_plugin_comes_up() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let env = web_env(&bed);
    // 较早的核心写下的记录：`vars` 里没有之后才加的 `bot_keys`。
    let path = bed._dir.path().join("plugins/model-keys/app.test.json");
    let mut stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    stored["vars"].as_object_mut().unwrap().remove("bot_keys");
    std::fs::write(&path, stored.to_string()).unwrap();

    // 核心重启：同一份数据目录和容器。
    let restarted = manager_with(bed.manager.engine.clone(), &bed._dir);
    restarted.restore().await.unwrap();
    let status = |m: &PluginManager| {
        m.list()
            .into_iter()
            .find(|p| p.id.as_str() == "app.test")
            .unwrap()
            .status
    };
    assert!(matches!(status(&restarted), PluginStatus::Running));

    // 网关就绪后对账：旧记录能读出来，不把插件标成异常，也不白重建容器。
    let failures = restarted.reconcile_models().await;
    assert!(failures.is_empty(), "{failures:?}");
    assert!(matches!(status(&restarted), PluginStatus::Running));
    assert_eq!(web_env(&bed), env);
    let detail = restarted
        .judged_detail(&PluginId::parse("app.test").unwrap(), &zh())
        .await
        .unwrap();
    assert!(detail.hints.is_empty());
}
