use super::*;

#[tokio::test]
async fn revoke_timeout_is_unknown_and_retried() {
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
    home.script.push([Step::Timeout]);
    let first = home
        .manager
        .settle_password(&home.id, &issued.id)
        .await
        .unwrap();
    assert!(matches!(first, Settle::Failed(CredentialError::Timeout)));
    assert_eq!(
        store.snapshot("app.test", &issued.id).unwrap().state,
        State::PendingRevoke
    );
    assert!(
        store
            .authenticate("app.test", &issued.value)
            .unwrap()
            .is_some()
    );

    let before = home.script.calls().len();
    home.script.push([Step::Ok(0, "", "")]);
    home.manager.reconcile_credentials(&home.id).await;
    assert_eq!(home.script.calls()[before].argv[1], "revoke");
    assert!(store.snapshot("app.test", &issued.id).is_err());
}

#[tokio::test]
async fn pending_revoke_only_retries_revoke() {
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
    store.begin_revoke("app.test", &issued.id).unwrap();
    let before = home.script.calls().len();
    home.script.push([Step::Ok(0, "", "")]);
    home.manager.reconcile_credentials(&home.id).await;
    let calls = home.script.calls()[before..].to_vec();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].argv[1], "revoke");
    assert!(store.snapshot("app.test", &issued.id).is_err());
}
