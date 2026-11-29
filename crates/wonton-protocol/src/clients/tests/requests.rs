//! 请求体往返，以及旧客户端不带新字段的请求照旧解析。

use super::*;

#[test]
fn every_request_round_trips() {
    round_trip(json!({"enabled": true}), SetEntryRequest { enabled: true });
    round_trip(
        json!({"label": "家里的 iPad"}),
        NewPasswordRequest {
            label: "家里的 iPad".into(),
        },
    );
    round_trip(
        json!({
            "suffix": "example.test", "provider": "desec",
            "credentials": [{"name": "DESEC_TOKEN", "value": "SECRET"}],
            "accept_terms": true,
        }),
        PutDomainRequest {
            suffix: Some("example.test".into()),
            provider: "desec".into(),
            credentials: vec![CredentialEntry {
                name: "DESEC_TOKEN".into(),
                value: SecretString::new("SECRET"),
            }],
            accept_terms: true,
        },
    );
    round_trip(
        json!({"kind": "router_forward", "port": 8443}),
        PutIngressRequest::RouterForward { port: 8443 },
    );
    round_trip(
        json!({
            "kind": "own_frps", "server_addr": "vps.example.test", "server_port": 7000,
            "server_name": "frps.example.test", "token": "SECRET", "ca_pem": "PEM",
        }),
        PutIngressRequest::OwnFrps {
            server_addr: "vps.example.test".into(),
            server_port: 7000,
            server_name: "frps.example.test".into(),
            token: SecretString::new("SECRET"),
            ca_pem: "PEM".into(),
        },
    );
    round_trip(
        json!({"kind": "cloudflare_tunnel", "token": "SECRET"}),
        PutIngressRequest::CloudflareTunnel {
            token: SecretString::new("SECRET"),
        },
    );
    round_trip(json!({"enabled": false}), PublicAccess { enabled: false });
    round_trip(
        json!({"label": "聚会", "ttl_seconds": 3600, "path": "/room"}),
        NewGuestLinkRequest {
            label: "聚会".into(),
            ttl_seconds: 3600,
            path: Some("/room".into()),
        },
    );
    round_trip(
        json!({"keep_shared_passwords": true}),
        RevokeDeviceRequest {
            keep_shared_passwords: true,
        },
    );
}

#[test]
fn old_device_revoke_request_still_parses() {
    let request: RevokeDeviceRequest = serde_json::from_value(json!({})).unwrap();
    assert!(!request.keep_shared_passwords);
}
