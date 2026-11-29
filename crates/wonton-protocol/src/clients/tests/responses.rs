//! 响应体整体往返；域名页的可选字段缺了也照旧解析。

use super::*;

#[test]
fn every_response_round_trips() {
    round_trip(json!([plugin_serde()]), vec![plugin()]);
    round_trip(
        serde_json::to_value(PasswordValue {
            username: "owner".into(),
            password: SecretString::new("SECRET"),
        })
        .unwrap(),
        PasswordValue {
            username: "owner".into(),
            password: SecretString::new("SECRET"),
        },
    );
    round_trip(serde_json::to_value(domain()).unwrap(), domain());
    round_trip(serde_json::to_value(ingress()).unwrap(), ingress());
    round_trip(
        serde_json::to_value(GuestLink {
            id: "g1".into(),
            label: "聚会".into(),
            expires_at_ms: 3,
            path: Some("/room".into()),
            last_used_at_ms: Some(2),
            url: Some("https://scribble.example.test/_wonton/guest/T".into()),
        })
        .unwrap(),
        GuestLink {
            id: "g1".into(),
            label: "聚会".into(),
            expires_at_ms: 3,
            path: Some("/room".into()),
            last_used_at_ms: Some(2),
            url: Some("https://scribble.example.test/_wonton/guest/T".into()),
        },
    );
    round_trip(serde_json::to_value(status()).unwrap(), status());
    round_trip(serde_json::to_value(password()).unwrap(), password());
}

#[test]
fn home_and_tail_are_optional_and_round_trip() {
    let mut named = domain();
    named.home = Some("alice".into());
    named.tail = Some("example.com".into());
    round_trip(serde_json::to_value(&named).unwrap(), named);

    let mut old = serde_json::to_value(domain()).unwrap();
    let object = old.as_object_mut().unwrap();
    object.remove("home");
    object.remove("tail");
    let parsed: DomainSettings = serde_json::from_value(old).unwrap();
    assert_eq!(parsed.home, None);
    assert_eq!(parsed.tail, None);
}

/// `plugin()` 的 JSON，用记录的写法手写一遍，防止字段名悄悄改掉。
fn plugin_serde() -> serde_json::Value {
    json!({
        "id": "app.immich.photos", "label": "Immich",
        "lan_url": "https://immich.lan.example.test:8483", "public_url": null,
        "entries": [
            {"kind": {"kind": "lan"}, "enabled": true},
            {"kind": {"kind": "tcp", "name": "ssh"}, "enabled": false},
        ],
        "auth": "credentials", "guests": true, "username": "owner",
        "passwords": [{
            "id": "pw1", "label": "家里的 iPad", "created_by_device": "iPad",
            "last_viewed_by": ["Mac"], "pending": "revoke",
        }],
        "public_rules": {"mode": "allow", "paths": ["/webhook"]},
        "blocked": "public_access_off",
    })
}
