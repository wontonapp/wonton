//! 直接写内网地址时，DNS 和 HTTP 都不碰就拒绝。

use super::*;

#[tokio::test]
async fn direct_private_literal_is_rejected_without_http_or_dns() {
    let dns = FakeDns::public();
    let http = FakeHttp::new(vec![]);
    let instance = verifier(dns.clone(), http.clone(), Arc::new(Clock::default()));
    for server in ["127.0.0.1:8448", "[::ffff:127.0.0.1]:8448", "[fc00::1]"] {
        assert_eq!(
            instance.verify(&token(server)).await,
            Err(ShareIdentityFailure::DiscoveryFailed)
        );
    }
    assert!(dns.queries.lock().unwrap().is_empty());
    assert_eq!(http.hits.load(Ordering::SeqCst), 0);
}
