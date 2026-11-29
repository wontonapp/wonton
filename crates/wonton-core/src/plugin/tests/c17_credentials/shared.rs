use super::*;

#[tokio::test]
async fn shared_password_rotated_on_device_revoke_unless_kept() {
    let home = shared_home().await;
    let store = store(&home);
    let issued = store
        .snapshot("app.test", "shared")
        .expect("安装时就发了共享密码");
    store.read("app.test", "shared", Some("device-a")).unwrap();
    let before = home.script.calls().len();
    let report = home
        .manager
        .revoke_passwords_for_device("device-a", false)
        .await
        .unwrap();
    assert!(report.pending_revokes.is_empty());
    assert_eq!(home.script.ops()[before..], ["rotate"]);
    let rotated = store.snapshot("app.test", "shared").unwrap();
    assert_eq!(rotated.state, State::Ready);
    assert_ne!(rotated.value, issued.value);

    // keep_shared：记录和值都留着、不跑命令，别的设备继续用老值。
    store.read("app.test", "shared", Some("device-a")).unwrap();
    let kept_value = store.snapshot("app.test", "shared").unwrap().value;
    // 老值上挂着一条已升级的连接，keep_shared 吊销不该断它。
    let receiver = store
        .authenticate("app.test", &kept_value)
        .unwrap()
        .unwrap();
    let before = home.script.calls().len();
    let kept_report = home
        .manager
        .revoke_passwords_for_device("device-a", true)
        .await
        .unwrap();
    assert_eq!(home.script.calls().len(), before);
    assert!(!*receiver.borrow());
    let kept = store.snapshot("app.test", "shared").unwrap();
    assert_eq!(kept.value, kept_value);
    assert_eq!(kept.state, State::Ready);
    // 重启后对账重发同一个值，不再换。
    home.manager.reconcile_credentials(&home.id).await;
    assert_eq!(
        store.snapshot("app.test", "shared").unwrap().value,
        kept_value
    );
    // 登录没结束的应用仍要列出来。
    assert_eq!(kept_report.ends_sessions_false, ["app.test"]);
    assert!(kept_report.pending_revokes.is_empty());
}

#[tokio::test]
async fn ends_sessions_false_listed_in_response() {
    // shared_home 的清单就是 `ends_sessions: false`。
    let home = shared_home().await;
    store(&home)
        .read("app.test", "shared", Some("device-a"))
        .unwrap();
    let report = home
        .manager
        .revoke_passwords_for_device("device-a", true)
        .await
        .unwrap();
    assert_eq!(report.ends_sessions_false, ["app.test"]);
}

#[tokio::test]
async fn deleted_shared_is_recreated_with_fixed_id() {
    let home = shared_home().await;
    let store = store(&home);
    store.revoke("app.test", "shared").unwrap();
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "共享", None)
        .await
        .unwrap()
    else {
        panic!("共享密码要当场签发");
    };
    assert_eq!(issued.id, "shared");
    let before = home.script.calls().len();
    home.manager.reconcile_credentials(&home.id).await;
    // 已经有了：对账不再补第二条，只按「无 verify 重发同值」再发一遍。
    assert_eq!(store.snapshots("app.test").len(), 1);
    assert_eq!(home.script.ops()[before..], ["issue"]);
    assert_eq!(
        home.script.calls()[before].stdin,
        Some(format!("{}\n", issued.value))
    );
}

#[tokio::test]
async fn concurrent_first_issue_only_one_wins() {
    let home = shared_home().await;
    let store = store(&home);
    store.revoke("app.test", "shared").unwrap();
    let (first, second) = tokio::join!(
        home.manager.issue_new(&home.id, "甲", None),
        home.manager.issue_new(&home.id, "乙", None),
    );
    let outcomes = [first, second];
    assert_eq!(
        outcomes
            .iter()
            .filter(|issue| matches!(issue, Ok(Issue::Done(_))))
            .count(),
        1
    );
    assert!(outcomes.iter().any(|issue| matches!(
        issue,
        Err(crate::clients::pending::IssueError::SharedExists)
    )));
    assert_eq!(store.snapshots("app.test").len(), 1);
}

#[tokio::test]
async fn shared_rotate_with_ends_sessions_drops_connections() {
    let auth = "          per_client: false\n          ends_sessions: true\n          rotate: [pw, rotate, '{name}']\n          issue: [pw, issue, '{name}']\n";
    let home = home(auth).await.unwrap();
    let store = store(&home);
    let old = store.snapshot("app.test", "shared").unwrap().value;
    let mut receiver = store.authenticate("app.test", &old).unwrap().unwrap();
    assert!(!*receiver.borrow());
    home.script.push([Step::Ok(0, "", "")]);
    let settled = home
        .manager
        .settle_password(&home.id, "shared")
        .await
        .unwrap();
    assert!(matches!(settled, Settle::Done));
    assert!(*receiver.borrow_and_update());
    // 新连接用新值建一个新守卫，不会被上一次的置位带走。
    let new = store.snapshot("app.test", "shared").unwrap().value;
    let fresh = store.authenticate("app.test", &new).unwrap().unwrap();
    assert!(!*fresh.borrow());
}
