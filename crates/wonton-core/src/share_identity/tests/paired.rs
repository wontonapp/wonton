//! 配对路由不走 DNS；非默认端口失败即停。

use super::*;

#[tokio::test]
async fn paired_route_skips_dns_and_nondefault_port_fails_closed() {
    let endpoint = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .clear_ip_transports()
        .bind_addr("127.0.0.1:0".parse::<std::net::SocketAddr>().unwrap())
        .unwrap()
        .bind()
        .await
        .unwrap();
    let (_paired, rx) = tokio::sync::watch::channel(std::collections::BTreeSet::new());
    let forwarder = Arc::new(
        wonton_tunnel::federation::FederationForwarder::bind(
            endpoint.clone(),
            "127.0.0.1:0".parse().unwrap(),
            Arc::new(|_| None),
            rx,
            Duration::from_secs(60),
            Duration::from_secs(1),
            None,
        )
        .await
        .unwrap(),
    );
    let dns = FakeDns::public();
    let http = FakeHttp::new(vec![response(200, r#"{"sub":"@bob:paired.example"}"#)]);
    let mut instance = verifier(dns.clone(), http.clone(), Arc::new(Clock::default()));
    instance.paired = Arc::new(move |_| Some(forwarder.clone()));
    assert_eq!(
        instance.verify(&token("paired.example")).await.unwrap(),
        "@bob:paired.example"
    );
    assert!(dns.queries.lock().unwrap().is_empty());
    assert!(http.requests.lock().unwrap()[0].1.is_empty());
    assert_eq!(
        instance.verify(&token("paired.example:443")).await,
        Err(ShareIdentityFailure::DiscoveryFailed)
    );
    assert!(dns.queries.lock().unwrap().is_empty());
    assert_eq!(http.hits.load(Ordering::SeqCst), 1);
    drop(instance);
    endpoint.close().await;
}
