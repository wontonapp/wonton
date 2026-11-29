//! 委派只换目的地不换身份，结果按 TTL 过期。

use super::*;

#[tokio::test]
async fn delegation_changes_destination_not_identity_and_cache_expires() {
    let dns = FakeDns::public();
    let http = FakeHttp::new(vec![
        response(200, r#"{"m.server":"delegated.example:443"}"#),
        response(200, r#"{"sub":"@bob:home.example"}"#),
        response(200, r#"{"sub":"@bob:delegated.example"}"#),
        response(200, r#"{"m.server":"replacement.example:443"}"#),
        response(200, r#"{"sub":"@bob:home.example"}"#),
    ]);
    let clock = Arc::new(Clock::default());
    let verifier = verifier(dns, http.clone(), clock.clone());
    assert!(verifier.verify(&token("home.example")).await.is_ok());
    clock.0.store(3599, Ordering::SeqCst);
    assert_eq!(
        verifier.verify(&token("home.example")).await,
        Err(ShareIdentityFailure::ServerNameMismatch)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 3);
    clock.0.store(3600, Ordering::SeqCst);
    assert!(verifier.verify(&token("home.example")).await.is_ok());
    let requests = http.requests.lock().unwrap();
    assert_eq!(
        requests[1].0,
        "delegated.example:443/_matrix/federation/v1/openid/userinfo"
    );
    assert_eq!(
        requests[4].0,
        "replacement.example:443/_matrix/federation/v1/openid/userinfo"
    );
}
