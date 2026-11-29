use super::*;

#[tokio::test]
async fn switch_blocked_until_first_issue() {
    let home = home(PER_CLIENT).await.unwrap();
    assert!(!home.manager.credentials_ready(&home.id));
    home.script.push([Step::Ok(0, "", "")]);
    home.manager
        .issue_new(&home.id, "手机", None)
        .await
        .unwrap();
    assert!(home.manager.credentials_ready(&home.id));
}

#[test]
fn command_timeout_30s() {
    assert_eq!(COMMAND_TIMEOUT, Duration::from_secs(30));
}
