use super::*;

#[tokio::test]
async fn unavailable_issue_leaves_pending_value() {
    let (docker, engine) = FakeDocker::start().await;
    docker.on_exec_output(|_, _, _| (0, String::new(), String::new()));
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine, &dir));
    manager.set_credential_exec(Arc::new(Script::default()));
    let id = PluginId::parse("app.test").unwrap();
    manager
        .install(
            &manifest(PER_CLIENT),
            &[wonton_protocol::manifest::Permission::NetworkClients],
            langs(),
        )
        .await
        .unwrap();
    let store = manager.client_passwords.clone().unwrap();
    // 停掉插件的服务：命令跑不成，值已经落盘、照旧能用。
    {
        let mut plugins = manager.plugins.write().unwrap();
        plugins.get_mut(&id).unwrap().serving.clear();
    }
    let Issue::Deferred(issued) = manager.issue_new(&id, "手机", None).await.unwrap() else {
        panic!("没在跑就该 202 路径");
    };
    assert_eq!(
        store.snapshot("app.test", &issued.id).unwrap().state,
        State::PendingRotate {
            next: Some(issued.value.clone())
        }
    );
    assert!(
        store
            .authenticate("app.test", &issued.value)
            .unwrap()
            .is_some()
    );
    assert!(matches!(
        store.snapshot("app.test", "nope"),
        Err(PasswordError::NotFound)
    ));
}

#[tokio::test]
async fn deferred_issue_without_rotate_is_retried_with_issue() {
    // per-client 的 rotate 可选：新签发落在待换，没 rotate 时启动重试必须走 issue。
    let auth = "          issue: [pw, issue, '{name}']\n          revoke: [pw, revoke, '{name}']\n          ends_sessions: false\n";
    let home = home(auth).await.unwrap();
    {
        let mut plugins = home.manager.plugins.write().unwrap();
        plugins.get_mut(&home.id).unwrap().serving.clear();
    }
    let Issue::Deferred(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("插件没在跑，应该 202");
    };
    // 恢复服务后启动对账：补 issue 落地，之后 Ready 记录无 verify 会被再发同一个值。
    {
        let mut plugins = home.manager.plugins.write().unwrap();
        plugins
            .get_mut(&home.id)
            .unwrap()
            .serving
            .insert("web".into());
    }
    home.script.push([Step::Ok(0, "", ""), Step::Ok(0, "", "")]);
    home.manager.reconcile_credentials(&home.id).await;
    let calls = home.script.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].argv[1], "issue");
    assert_eq!(calls[0].stdin, Some(format!("{}\n", issued.value)));
    assert_eq!(calls[1].argv[1], "issue");
    assert_eq!(calls[1].stdin, Some(format!("{}\n", issued.value)));
    let stored = store(&home).snapshot("app.test", &issued.id).unwrap();
    assert_eq!(stored.state, State::Ready);
    assert_eq!(stored.value, issued.value);
}
