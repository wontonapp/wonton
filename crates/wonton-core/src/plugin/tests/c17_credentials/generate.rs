use super::*;

#[tokio::test]
async fn generates_reads_first_line_only() {
    let mut auth = PER_CLIENT.to_owned();
    auth.push_str("          generates: true\n");
    let home = home(&auth).await.unwrap();
    home.script.push([Step::Ok(0, "  abc  \n第二批\n", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("一样要当场签发");
    };
    assert_eq!(issued.value, "abc");
    assert_eq!(home.script.calls()[0].stdin, None);

    // 4 KiB 截断，且不切坏字符。
    let long = "x".repeat(5000);
    home.script.push([Step::Out(long)]);
    let snapshot = store(&home).snapshot("app.test", &issued.id).unwrap();
    let generated = home
        .manager
        .issue_password(&home.id, &snapshot, true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(generated.len(), 4096);
}

#[tokio::test]
async fn generates_with_empty_stdout_stays_pending() {
    let mut auth = PER_CLIENT.to_owned();
    auth.push_str("          generates: true\n");
    let home = home(&auth).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Failed { issued, error } = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("没有输出应该失败");
    };
    assert!(matches!(error, CredentialError::Failed { code: 0, .. }));
    let stored = store(&home).snapshot("app.test", &issued.id).unwrap();
    assert_eq!(stored.state, State::PendingRotate { next: None });
    assert!(!home.manager.credentials_ready(&home.id));
}

#[tokio::test]
async fn shared_generated_empty_output_retries_without_stdin() {
    let home = shared_generated_home().await;
    let store = store(&home);
    assert_eq!(
        store.snapshot("app.test", "shared").unwrap().state,
        State::PendingRotate { next: None }
    );

    // 应用没输出：仍是待换，下次还要跑 issue、且不给标准输入。
    home.manager.reconcile_credentials(&home.id).await;
    assert_eq!(
        store.snapshot("app.test", "shared").unwrap().state,
        State::PendingRotate { next: None }
    );
    let before = home.script.calls().len();
    home.script.push([Step::Out("from-app\n".into())]);
    home.manager.reconcile_credentials(&home.id).await;
    let calls = home.script.calls()[before..].to_vec();
    // 共享清单带 rotate：重试跑 rotate、不给标准输入，新值从标准输出读。
    assert_eq!(calls[0].argv[1], "rotate");
    assert_eq!(calls[0].stdin, None);
    let stored = store.snapshot("app.test", "shared").unwrap();
    assert_eq!(stored.state, State::Ready);
    assert_eq!(stored.value, "from-app");
}
