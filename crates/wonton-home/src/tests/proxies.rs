//! 代理归属、域名规则、入口名额和通配子域。

use super::*;

#[tokio::test]
async fn proxy_ownership_and_entry_quota_cannot_be_bypassed() {
    let fixture = Fixture::new().await;
    let response = fixture.register(&key(1), &fixture.invite().await).await;
    let home = response["home"].as_str().unwrap();
    let token = response["frp_token"].as_str().unwrap();
    for domain in [
        format!("lan.{home}.homes.test"),
        format!("x.lan.{home}.homes.test"),
        "another.homes.test".into(),
    ] {
        assert_eq!(fixture.hook("NewProxy",home,token,json!({"proxy_type":"https","proxy_name":format!("{home}.bad"),"custom_domains":[domain]})).await["reject"],true);
    }
    for n in 0..5 {
        assert_eq!(fixture.hook("NewProxy",home,token,json!({"proxy_type":"https","proxy_name":format!("{home}.p{n}"),"custom_domains":[format!("p{n}.{home}.homes.test")]})).await["reject"],false);
    }
    assert_eq!(fixture.hook("NewProxy",home,token,json!({"proxy_type":"https","proxy_name":format!("{home}.sixth"),"custom_domains":[format!("sixth.{home}.homes.test")]})).await["reject"],true);
    assert_eq!(
        fixture
            .hook(
                "CloseProxy",
                home,
                token,
                json!({"proxy_name":"another.matrix"})
            )
            .await["reject"],
        true
    );
    assert_eq!(
        fixture
            .hook(
                "CloseProxy",
                home,
                token,
                json!({"proxy_name":format!("{home}.p0")})
            )
            .await["reject"],
        false
    );
    assert_eq!(fixture.hook("NewProxy",home,token,json!({"proxy_type":"https","proxy_name":format!("{home}.sixth"),"custom_domains":[format!("sixth.{home}.homes.test")]})).await["reject"],false);
    fixture
        .app
        .runtime
        .lock()
        .await
        .connections
        .insert(home.into(), 100);
    assert_eq!(
        fixture.hook("NewUserConn", home, token, json!({})).await["reject"],
        true
    );
    fixture
        .app
        .store
        .lock()
        .await
        .data
        .homes
        .get_mut(home)
        .unwrap()
        .usage_bytes = 100_000_000_000;
    assert_eq!(
        fixture.hook("Ping", home, token, json!({})).await["reject"],
        true
    );
}

#[test]
fn home_proxy_domains_accept_apex_and_one_wildcard() {
    let d = |value: &str| json!(value);
    assert!(crate::hooks::home_domains_ok(
        &[d("alice.homes.test")],
        "alice",
        "homes.test"
    ));
    assert!(crate::hooks::home_domains_ok(
        &[d("alice.homes.test"), d("*.alice.homes.test")],
        "alice",
        "homes.test"
    ));
    assert!(crate::hooks::home_domains_ok(
        &[d("*.alice.homes.test")],
        "alice",
        "homes.test"
    ));
    assert!(!crate::hooks::home_domains_ok(
        &[d("other.homes.test")],
        "alice",
        "homes.test"
    ));
    assert!(!crate::hooks::home_domains_ok(
        &[d("alice.homes.test"), d("other.homes.test")],
        "alice",
        "homes.test"
    ));
    assert!(!crate::hooks::home_domains_ok(
        &[
            d("alice.homes.test"),
            d("*.alice.homes.test"),
            d("extra.homes.test")
        ],
        "alice",
        "homes.test"
    ));
}

#[tokio::test]
async fn wildcard_proxy_still_uses_one_of_five_slots() {
    let fixture = Fixture::new().await;
    let response = fixture.register(&key(1), &fixture.invite().await).await;
    let home = response["home"].as_str().unwrap();
    let token = response["frp_token"].as_str().unwrap();
    let proxy = |name: &str, domain: String| json!({"proxy_type":"https","proxy_name":format!("{home}.{name}"),"custom_domains":[domain]});
    assert_eq!(
        fixture
            .hook(
                "NewProxy",
                home,
                token,
                proxy("wild", format!("*.{home}.homes.test"))
            )
            .await["reject"],
        false
    );
    for n in 0..4 {
        assert_eq!(
            fixture
                .hook(
                    "NewProxy",
                    home,
                    token,
                    proxy(&format!("p{n}"), format!("p{n}.{home}.homes.test")),
                )
                .await["reject"],
            false
        );
    }
    assert_eq!(
        fixture
            .hook(
                "NewProxy",
                home,
                token,
                proxy("sixth", format!("sixth.{home}.homes.test")),
            )
            .await["reject"],
        true
    );
}
