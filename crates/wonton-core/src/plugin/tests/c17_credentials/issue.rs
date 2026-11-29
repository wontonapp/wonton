use super::*;

#[tokio::test]
async fn issue_overwrites_and_is_idempotent() {
    let home = home(PER_CLIENT).await.unwrap();
    home.script.push([Step::Ok(0, "", "")]);
    let Issue::Done(issued) = home
        .manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap()
    else {
        panic!("插件在跑就该当场签发");
    };
    let stored = store(&home).snapshot("app.test", &issued.id).unwrap();
    assert_eq!(stored.state, State::Ready);
    // 再发一次同一个值：应用看到的就是同一个值，落地值不变。
    home.script.push([Step::Ok(0, "", "")]);
    home.manager
        .issue_password(&home.id, &stored, false)
        .await
        .unwrap();
    let again = store(&home).snapshot("app.test", &issued.id).unwrap();
    assert_eq!(again.value, issued.value);
    assert_eq!(
        home.script.stdins(),
        [
            Some(format!("{}\n", issued.value)),
            Some(format!("{}\n", issued.value))
        ]
    );
}
