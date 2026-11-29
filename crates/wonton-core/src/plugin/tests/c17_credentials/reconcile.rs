use super::*;

#[tokio::test]
async fn rotate_pending_survives_restart() {
    let home = home(PER_CLIENT).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("先发出去");
    };
    let store = store(&home);
    store
        .begin_rotate("app.test", &issued.id, Some("next-value".into()))
        .unwrap();
    // 重启：重新打开同一个文件，待换状态还在，旧值照旧能用。
    let reopened = PasswordStore::open(home.dir.path()).unwrap();
    assert_eq!(
        reopened.snapshot("app.test", &issued.id).unwrap().state,
        State::PendingRotate {
            next: Some("next-value".into())
        }
    );
    assert!(
        reopened
            .authenticate("app.test", &issued.value)
            .unwrap()
            .is_some()
    );
    drop(reopened);
    home.script.push([Step::Ok(0, "", "")]);
    home.manager.reconcile_credentials(&home.id).await;
    let after = store.snapshot("app.test", &issued.id).unwrap();
    assert_eq!(after.state, State::Ready);
    assert_eq!(after.value, "next-value");
    assert!(
        store
            .authenticate("app.test", &issued.value)
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn reconcile_never_reissues_superseded_value() {
    let home = home(PER_CLIENT).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("先发出去");
    };
    store(&home)
        .begin_rotate("app.test", &issued.id, Some("fresh".into()))
        .unwrap();
    let before = home.script.calls().len();
    home.script.push([Step::Ok(0, "", ""), Step::Ok(0, "", "")]);
    home.manager.reconcile_credentials(&home.id).await;
    let calls = home.script.calls()[before..].to_vec();
    // 清单没有 rotate：重试用 issue 覆盖，发的是待换新值；落地后按 verify 对账。
    assert_eq!(home.script.ops()[before..], ["issue", "verify"]);
    assert_eq!(calls[0].stdin, Some("fresh\n".into()));
    assert_eq!(
        store(&home).snapshot("app.test", &issued.id).unwrap().value,
        "fresh"
    );
}

#[tokio::test]
async fn concurrent_reconcile_runs_one_rotate() {
    let home = home(PER_CLIENT).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("先发出去");
    };
    store(&home)
        .begin_rotate("app.test", &issued.id, Some("only-once".into()))
        .unwrap();
    let before = home.script.calls().len();
    tokio::join!(
        home.manager.reconcile_credentials(&home.id),
        home.manager.reconcile_credentials(&home.id),
    );
    let calls = home.script.calls()[before..].to_vec();
    // 没有 rotate 命令：重试是 issue；第二个对账只补一次 verify，不再重发值。
    assert_eq!(home.script.ops()[before..], ["issue", "verify", "verify"]);
    assert_eq!(calls[0].stdin, Some("only-once\n".into()));
    assert_eq!(
        store(&home).snapshot("app.test", &issued.id).unwrap().value,
        "only-once"
    );
}

#[tokio::test]
async fn concurrent_reconcile_and_settle_do_not_overlap() {
    let home = home(PER_CLIENT).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("先发出去");
    };
    store(&home)
        .begin_rotate("app.test", &issued.id, Some("next".into()))
        .unwrap();
    let before = home.script.calls().len();
    let (_, settled) = tokio::join!(
        home.manager.reconcile_credentials(&home.id),
        home.manager.settle_password(&home.id, &issued.id),
    );
    settled.unwrap();
    // 换值先拿锁，吊销等它落盘后才跑：命令一条接一条，不叠着。
    // 没有 rotate 命令：重试是 issue；对账里 verify 过了才轮到吊销。
    assert_eq!(home.script.ops()[before..], ["issue", "verify", "revoke"]);
    assert!(store(&home).snapshot("app.test", &issued.id).is_err());
}

#[tokio::test]
async fn generated_reconcile_without_rotate_keeps_pending_on_timeout() {
    // per-client、generates、没有 rotate：超时后应用可能已经换了值，记录要留在待换。
    let auth = "          generates: true\n          issue: [pw, issue, '{name}']\n          verify: [pw, verify, '{name}']\n          revoke: [pw, revoke, '{name}']\n          ends_sessions: false\n";
    let home = home(auth).await.unwrap();
    home.script.push([Step::Ok(0, "first", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("先发出去");
    };
    home.script.push([Step::Ok(1, "", ""), Step::Timeout]);
    home.manager.reconcile_credentials(&home.id).await;
    let stored = store(&home).snapshot("app.test", &issued.id).unwrap();
    assert_eq!(stored.state, State::PendingRotate { next: None });
    assert!(
        store(&home)
            .authenticate("app.test", &issued.value)
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn pending_retry_runs_without_a_start() {
    let home = home(PER_CLIENT).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("先发出去");
    };
    let store = store(&home);
    store
        .begin_rotate("app.test", &issued.id, Some("next".into()))
        .unwrap();
    let before = home.script.calls().len();
    home.manager.retry_pending_credentials(&home.id).await;
    assert_eq!(home.script.ops()[before..], ["issue"]);
    assert_eq!(
        store.snapshot("app.test", &issued.id).unwrap().value,
        "next"
    );
}
