//! 暂停封掉 DNS 和全部准入钩子，恢复后重新放行。

use super::*;

#[tokio::test]
async fn suspension_removes_dns_and_rejects_all_admission_hooks() {
    let fixture = Fixture::new().await;
    let response = fixture.register(&key(1), &fixture.invite().await).await;
    let home = response["home"].as_str().unwrap();
    let token = response["frp_token"].as_str().unwrap();
    let proxy = json!({"proxy_type":"https","proxy_name":format!("{home}.matrix"),"custom_domains":[format!("{home}.homes.test")]});
    let admitted = fixture.hook("NewProxy", home, token, proxy.clone()).await;
    assert_eq!(admitted["reject"], false);
    assert_eq!(admitted["content"]["bandwidth_limit"], "5MB");
    assert_eq!(admitted["content"]["bandwidth_limit_mode"], "server");
    admin::execute(
        &fixture.app,
        Command::Suspend {
            home: home.into(),
            reason: "complaint".into(),
        },
    )
    .await
    .unwrap();
    for op in ["Login", "NewProxy", "NewUserConn", "Ping"] {
        assert_eq!(
            fixture.hook(op, home, token, proxy.clone()).await["reject"],
            true,
            "{op}"
        );
    }
    let status: Value = fixture
        .request(&key(1), "GET", &format!("/homes/{home}"), json!({}))
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(status["suspended"], true);
    assert_eq!(status["reason"], "complaint");
    admin::execute(&fixture.app, Command::Resume { home: home.into() })
        .await
        .unwrap();
    assert_eq!(
        fixture.hook("Login", home, token, json!({})).await["reject"],
        false
    );
}
