use super::*;

#[tokio::test]
async fn verify_then_issue_on_invalid() {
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
    let before = home.script.calls().len();
    home.script
        .push([Step::Ok(1, "", "旧值不认了"), Step::Ok(0, "", "")]);
    home.manager.reconcile_credentials(&home.id).await;
    let calls = home.script.calls()[before..].to_vec();
    assert_eq!(calls[0].argv[1], "verify");
    assert_eq!(calls[1].argv[1], "issue");
    // 无效就重发同一个值，不换。
    assert_eq!(calls[1].stdin, Some(format!("{}\n", issued.value)));
    assert_eq!(
        store(&home).snapshot("app.test", &issued.id).unwrap().value,
        issued.value
    );
}

#[tokio::test]
async fn verify_unknown_keeps_value() {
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
    let snapshot = store(&home).snapshot("app.test", &issued.id).unwrap();
    home.script.push([Step::Engine]);
    assert_eq!(
        home.manager.verify_password(&home.id, &snapshot).await,
        Verify::Unknown
    );
    assert_eq!(
        store(&home).snapshot("app.test", &issued.id).unwrap().value,
        issued.value
    );
}
