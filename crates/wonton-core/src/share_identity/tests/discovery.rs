//! Wonton 发现校验端点和中继地址，只缓存成功结果。

use super::*;

#[tokio::test]
async fn wonton_discovery_validates_endpoint_relays_and_caches_only_successes() {
    let endpoint = iroh::SecretKey::generate().public().to_string();
    let good =
        serde_json::json!({"endpoint_id": endpoint, "relay_urls": ["https://relay.example/"]})
            .to_string();
    let bad = serde_json::json!({"endpoint_id": endpoint, "relay_urls": ["http://relay.example/"]})
        .to_string();
    let http = FakeHttp::new(vec![
        response(404, ""),
        response(200, &bad),
        response(200, &good),
        response(404, ""),
    ]);
    let clock = Arc::new(Clock::default());
    let instance = verifier(FakeDns::public(), http.clone(), clock.clone());
    assert!(
        instance
            .discover_wonton("home.example")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        instance.discover_wonton("home.example").await,
        Err(ShareIdentityFailure::DiscoveryFailed)
    );
    assert_eq!(
        instance
            .discover_wonton("home.example")
            .await
            .unwrap()
            .unwrap()
            .endpoint_id,
        endpoint
    );
    clock.0.store(3599, Ordering::SeqCst);
    assert!(
        instance
            .discover_wonton("home.example")
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 3);
    clock.0.store(3600, Ordering::SeqCst);
    assert!(
        instance
            .discover_wonton("home.example")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 4);
}
