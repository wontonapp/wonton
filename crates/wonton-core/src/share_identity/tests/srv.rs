//! SRV 顺序、8448 回退只限规范场景；瞬时失败不回退，现代 SRV 挡住旧查询，根目标不回落。

use super::*;

#[tokio::test]
async fn matrix_srv_order_and_8448_fallback_are_spec_scoped() {
    let dns = FakeDns::public();
    dns.srv
        .lock()
        .unwrap()
        .extend([Ok(None), Ok(Some(vec![srv("target.example", 9448)]))]);
    let http = FakeHttp::new(vec![
        response(404, ""),
        response(200, r#"{"sub":"@bob:home.example"}"#),
    ]);
    let first = verifier(dns.clone(), http.clone(), Arc::new(Clock::default()));
    assert!(first.verify(&token("home.example")).await.is_ok());
    assert_eq!(
        &dns.queries.lock().unwrap()[1..3],
        &["_matrix-fed._tcp.home.example", "_matrix._tcp.home.example"]
    );
    {
        let requests = http.requests.lock().unwrap();
        assert_eq!(
            requests[1].0,
            "home.example:9448/_matrix/federation/v1/openid/userinfo"
        );
        assert_eq!(requests[1].1[0].port(), 9448);
    }
    let dns = FakeDns::public();
    let http = FakeHttp::new(vec![
        response(404, ""),
        response(200, r#"{"sub":"@bob:other.example"}"#),
    ]);
    let verifier = verifier(dns, http.clone(), Arc::new(Clock::default()));
    assert!(verifier.verify(&token("other.example")).await.is_ok());
    let second_request = http.requests.lock().unwrap()[1].0.clone();
    assert!(second_request.starts_with("other.example:8448/"));
}

#[tokio::test]
async fn srv_transient_failure_is_not_a_fallback_signal() {
    let dns = FakeDns::public();
    dns.srv
        .lock()
        .unwrap()
        .push_back(Err(ShareIdentityFailure::DiscoveryFailed));
    let http = FakeHttp::new(vec![response(404, "")]);
    let verifier = verifier(dns.clone(), http.clone(), Arc::new(Clock::default()));
    assert_eq!(
        verifier.verify(&token("home.example")).await,
        Err(ShareIdentityFailure::DiscoveryFailed)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 1);
    assert_eq!(dns.queries.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn modern_srv_prevents_legacy_lookup_and_root_target_prevents_fallback() {
    for target in ["modern.example", ""] {
        let dns = FakeDns::public();
        dns.srv
            .lock()
            .unwrap()
            .push_back(Ok(Some(vec![srv(target, 9448)])));
        let http = FakeHttp::new(vec![
            response(404, ""),
            response(200, r#"{"sub":"@bob:home.example"}"#),
        ]);
        let instance = verifier(dns.clone(), http.clone(), Arc::new(Clock::default()));
        let result = instance.verify(&token("home.example")).await;
        assert_eq!(result.is_ok(), !target.is_empty());
        if target.is_empty() {
            assert_eq!(result, Err(ShareIdentityFailure::DiscoveryFailed));
        }
        assert!(
            !dns.queries
                .lock()
                .unwrap()
                .iter()
                .any(|q| q.starts_with("_matrix._tcp"))
        );
    }
}
