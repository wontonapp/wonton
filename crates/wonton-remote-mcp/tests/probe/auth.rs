//! 401/403 的归属：OAuth 元数据发现、带转发头时的密钥拒绝、裸 401 要密钥。

use axum::http::StatusCode;
use serde_json::json;

use super::probe_support::{Options, Server, config, probe, simple};

#[tokio::test]
async fn probe_401_resource_metadata_needs_oauth() {
    let remote = Server::remote(Options {
        status: StatusCode::UNAUTHORIZED,
        challenge: Some("Basic realm=\"other\", Bearer realm=\"mcp,remote\", resource_metadata=\"https://auth.example.com/metadata\"".to_owned()),
        ..Options::default()
    }).await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "needs_oauth");
    assert_eq!(result["http_status"], 401);
    assert_eq!(remote.requests().len(), 1);
}

#[tokio::test]
async fn probe_401_wellknown_only_needs_oauth() {
    let remote = Server::remote(Options {
        status: StatusCode::UNAUTHORIZED,
        well_known: Some("/.well-known/oauth-protected-resource".to_owned()),
        ..Options::default()
    })
    .await;
    assert_eq!(simple(&remote).await["outcome"], "needs_oauth");
    let paths: Vec<_> = remote
        .requests()
        .iter()
        .map(|request| request.uri.path().to_owned())
        .collect();
    assert_eq!(
        paths,
        [
            "/mcp",
            "/.well-known/oauth-protected-resource/mcp",
            "/.well-known/oauth-protected-resource"
        ]
    );
}

#[tokio::test]
async fn probe_401_path_wellknown_needs_oauth() {
    let remote = Server::remote(Options {
        status: StatusCode::UNAUTHORIZED,
        well_known: Some("/.well-known/oauth-protected-resource/mcp".to_owned()),
        ..Options::default()
    })
    .await;
    assert_eq!(simple(&remote).await["outcome"], "needs_oauth");
    assert_eq!(remote.requests().len(), 2);
}

#[tokio::test]
async fn probe_401_bare_needs_header_secret() {
    let remote = Server::remote(Options {
        status: StatusCode::UNAUTHORIZED,
        ..Options::default()
    })
    .await;
    let result = simple(&remote).await;
    assert_eq!(result["outcome"], "needs_header_secret");
    assert_eq!(result["http_status"], 401);
    assert_eq!(remote.requests().len(), 3);
}

#[tokio::test]
async fn probe_401_invalid_metadata_does_not_claim_oauth() {
    for metadata in [
        json!({}),
        json!({"resource":"https://other.example.com/mcp"}),
        json!({"resource":42}),
    ] {
        let remote = Server::remote(Options {
            status: StatusCode::UNAUTHORIZED,
            challenge: Some(
                "Basic resource_metadata=\"https://auth.example.com/metadata\"".to_owned(),
            ),
            well_known: Some("/.well-known/oauth-protected-resource/mcp".to_owned()),
            metadata: Some(metadata),
            ..Options::default()
        })
        .await;
        assert_eq!(simple(&remote).await["outcome"], "needs_header_secret");
    }
}

#[tokio::test]
async fn probe_401_with_forwarded_header_is_secret_rejected() {
    let remote = Server::remote(Options {
        status: StatusCode::UNAUTHORIZED,
        challenge: Some(
            "Bearer resource_metadata=\"https://auth.example.com/metadata\"".to_owned(),
        ),
        ..Options::default()
    })
    .await;
    let result = probe(
        &remote.url,
        config(),
        "header",
        json!({"Authorization":"Bearer secret-test-value"}),
    )
    .await;
    assert_eq!(result["outcome"], "secret_rejected");
    assert_eq!(remote.requests().len(), 1);
    assert_eq!(
        remote.requests()[0].headers["authorization"],
        "Bearer secret-test-value"
    );
    assert!(!result.to_string().contains("secret-test-value"));
}

#[tokio::test]
async fn probe_403_with_forwarded_header_is_secret_rejected() {
    let remote = Server::remote(Options {
        status: StatusCode::FORBIDDEN,
        ..Options::default()
    })
    .await;
    let result = probe(
        &remote.url,
        config(),
        "header",
        json!({"X-Api-Key":"secret-test-value"}),
    )
    .await;
    assert_eq!(result["outcome"], "secret_rejected");
    assert_eq!(result["http_status"], 403);
    assert_eq!(remote.requests().len(), 1);
}
