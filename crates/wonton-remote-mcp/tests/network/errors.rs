//! 错误脱敏和截止时间：分类文案不带目标和凭据，DNS 有截止且报错脱敏。

use std::time::Duration;

use serde_json::Value;
use wonton_remote_mcp::{AddressPolicy, Config, NetworkError};

use super::network_support::{client, connector, forward};

#[test]
fn classified_errors_never_include_target_or_credentials() {
    for error in [
        NetworkError::BlockedAddress,
        NetworkError::Unreachable,
        NetworkError::ProxyUnavailable,
        NetworkError::InvalidInput,
    ] {
        assert_eq!(error.to_string(), error.detail());
        assert!(!error.detail().contains("https://"));
        assert!(!error.detail().contains("secret"));
    }
    let config = Config::default();
    assert_eq!(config.address_policy, AddressPolicy::PublicOnly);
    assert!(config.proxy.is_none());
    assert_eq!(config.connect_timeout, Duration::from_secs(10));
    assert_eq!(config.probe_timeout, Duration::from_secs(15));
}

#[tokio::test]
async fn dns_has_a_deadline_and_errors_are_redacted() {
    struct PendingResolver;
    impl wonton_remote_mcp::Resolver for PendingResolver {
        fn resolve(&self, _host: &str) -> wonton_remote_mcp::ResolveFuture {
            Box::pin(std::future::pending())
        }
    }
    let service = connector(Config {
        resolver: std::sync::Arc::new(PendingResolver),
        connect_timeout: Duration::from_millis(50),
        ..Config::default()
    })
    .await;
    let response = tokio::time::timeout(
        Duration::from_secs(1),
        forward(
            &client(),
            service.address,
            "https://sensitive.example/url-secret?token=query-secret",
        ),
    )
    .await
    .unwrap();
    let text = response.text().await.unwrap();
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["outcome"], "unreachable");
    for secret in ["sensitive.example", "url-secret", "query-secret"] {
        assert!(!text.contains(secret));
    }
}
