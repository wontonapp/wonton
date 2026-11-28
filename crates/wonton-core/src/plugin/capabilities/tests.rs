use super::*;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::Manifest;

#[test]
fn variable_names_follow_the_rule() {
    assert_eq!(variable_stem("models"), "MODELS");
    assert_eq!(var_url("models"), "WONTON_MODELS_URL");
    assert_eq!(var_key("models"), "WONTON_MODELS_KEY");
    assert_eq!(alias("models"), "models.wonton.internal");
    assert_eq!(var_url("x-acme.ledger"), "WONTON_X_ACME_LEDGER_URL");
    assert_eq!(var_key("x-acme.ledger"), "WONTON_X_ACME_LEDGER_KEY");
    assert_eq!(alias("x-acme.ledger"), "x-acme.ledger.wonton.internal");
}

/// 契约：能力表的别名和网关转发认得的主机是同一套——能力的访问走模型网关同一条转发路径
/// （WebSocket 升级、流式不缓冲、不限时），第 2 步接 `<能力>.wonton.internal` 时不得另起一套。
#[test]
fn aliases_route_through_the_same_gateway_path() {
    assert_eq!(alias(MODELS.name), crate::config::PLUGIN_MODELS_HOST);
    for capability in ALL {
        if has_no_consumer(capability.name) {
            continue; // 没有使用方声明：出网插件拿的是 WONTON_PROXY_URL，matrix_rtc 经 Matrix 对外地址。
        }
        assert!(
            alias(capability.name).ends_with(".wonton.internal"),
            "{}",
            alias(capability.name)
        );
    }
}

#[test]
fn third_party_names_are_recognized() {
    assert!(is_third_party("x-acme.ledger"));
    assert!(is_third_party("x-acme.ledger-v2"));
    assert!(!is_third_party("models"));
    assert!(!is_third_party("x-acme"));
    assert!(!is_third_party("x-.ledger"));
    assert!(!is_third_party("x-acme."));
    assert!(!is_third_party("x-ACME.ledger"));
    assert!(!is_third_party("x-acme.LEDGER"));
    assert!(!is_third_party("x-acme.led ger"));
}

fn manifest(requires: &[&str], wants: &[&str], provides: bool) -> Manifest {
    // provides 的专用字段（models）的合法性由 provides::validate 管，这里用通用条目当提供方。
    serde_json::from_value(serde_json::json!({
        "spec": "0.6",
        "id": "app.example",
        "version": "1.0.0",
        "kind": "app",
        "title": {"en": "Example"},
        "description": {"en": "Example plugin"},
        "permissions": [],
        "requires": requires,
        "wants": wants,
        "provides": if provides {
            serde_json::json!({"torrent_client": {"service": "qbittorrent", "port": 8080}})
        } else {
            serde_json::Value::Null
        },
    }))
    .unwrap()
}

#[test]
fn known_capability_names_pass() {
    validate(&manifest(&["jellyfin"], &[], false), &Languages::default()).unwrap();
    validate(&manifest(&[], &["models"], false), &Languages::default()).unwrap();
    validate(&manifest(&[], &[], false), &Languages::default()).unwrap();
}

/// 网关不是安装门槛：`models` 只走 `wants`；提供方自己提供它时照 ADR-0061 第 9 节可以 requires。
#[test]
fn models_never_in_requires() {
    let e = validate(&manifest(&["models"], &[], false), &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("wants"), "{e}");
    let provider: Manifest = serde_json::from_value(serde_json::json!({
        "spec": "0.6",
        "id": "app.example",
        "version": "1.0.0",
        "kind": "system",
        "title": {"en": "Example"},
        "description": {"en": "Example plugin"},
        "permissions": [],
        "requires": ["models"],
        "provides": {"models": {
            "service": "magpie",
            "port": 8080,
        "apis": {"openai": "/v1"},
            "default_model": "group/default",
            "credentials": {"issue": ["issue", "{name}"], "revoke": ["revoke", "{name}"]}
        }},
    }))
    .unwrap();
    validate(&provider, &Languages::default()).unwrap();
}

#[test]
fn third_party_capability_names_pass() {
    validate(
        &manifest(&["x-acme.ledger"], &[], false),
        &Languages::default(),
    )
    .unwrap();
    validate(
        &manifest(&[], &["x-acme.ledger"], false),
        &Languages::default(),
    )
    .unwrap();
}

#[test]
fn unknown_names_are_refused_with_an_upgrade_hint() {
    let e = validate(&manifest(&["search"], &[], false), &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("search"));
}

#[test]
fn malformed_third_party_names_get_their_own_error() {
    let e = validate(&manifest(&["x-acme"], &[], false), &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("x-acme"));
}

#[test]
fn a_capability_cannot_be_both_required_and_wanted() {
    let e = validate(
        &manifest(&["jellyfin"], &["jellyfin"], false),
        &Languages::default(),
    )
    .unwrap_err();
    assert!(e.to_string().contains("jellyfin"));
}

#[test]
fn providers_cannot_require() {
    let e = validate(&manifest(&["jellyfin"], &[], true), &Languages::default()).unwrap_err();
    // 文字按语言协商，断言只看行为：提供能力的插件不能 requires。
    drop(e);
}

/// 出网代理和 matrix_rtc 的使用方不是插件，写进 requires/wants 当场报错。
#[test]
fn capabilities_without_consumers_cannot_be_declared() {
    for name in ["egress_proxy", "matrix_rtc"] {
        let e = validate(&manifest(&[name], &[], false), &Languages::default()).unwrap_err();
        assert!(e.to_string().contains(name));
        let e = validate(&manifest(&[], &[name], false), &Languages::default()).unwrap_err();
        assert!(e.to_string().contains(name));
    }
}

#[test]
fn duplicates_are_refused() {
    let e = validate(
        &manifest(&["jellyfin", "jellyfin"], &[], false),
        &Languages::default(),
    )
    .unwrap_err();
    assert!(e.to_string().contains("jellyfin"));
}

fn manifest_with_provides(provides: serde_json::Value) -> Manifest {
    serde_json::from_value(serde_json::json!({
        "spec": "0.6",
        "id": "app.example",
        "version": "1.0.0",
        "kind": "app",
        "title": {"en": "Example"},
        "description": {"en": "Example plugin"},
        "permissions": [],
        "provides": provides,
    }))
    .unwrap()
}

#[test]
fn third_party_providers_pass() {
    let manifest = manifest_with_provides(serde_json::json!({
        "x-acme.ledger": {
            "service": "ledger",
            "port": 8080,
            "credentials": {
                "issue": ["issue", "{name}"],
                "revoke": ["revoke", "{name}"],
            },
        },
    }));
    validate(&manifest, &Languages::default()).unwrap();
}

#[test]
fn jellyfin_providers_must_declare_credentials() {
    let manifest = manifest_with_provides(
        serde_json::json!({"jellyfin": {"service": "jellyfin", "port": 8096}}),
    );
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("jellyfin"));
    assert!(e.to_string().contains("credentials"));
}

#[test]
fn torrent_client_providers_cannot_declare_credentials() {
    let manifest = manifest_with_provides(serde_json::json!({
        "torrent_client": {
            "service": "qbittorrent",
            "port": 8080,
            "credentials": {"issue": ["i", "{name}"], "revoke": ["r", "{name}"]},
        },
    }));
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("torrent_client"));
    assert!(e.to_string().contains("credentials"));

    let manifest = manifest_with_provides(
        serde_json::json!({"torrent_client": {"service": "q", "port": 8080}}),
    );
    validate(&manifest, &Languages::default()).unwrap();
}

#[test]
fn personal_data_providers_must_declare_credentials() {
    let manifest = manifest_with_provides(
        serde_json::json!({"personal_data": {"service": "store", "port": 8090}}),
    );
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("personal_data"));
    assert!(e.to_string().contains("credentials"));
}

#[test]
fn unknown_provided_capabilities_are_refused() {
    let manifest =
        manifest_with_provides(serde_json::json!({"search": {"service": "searxng", "port": 8080}}));
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("search"));
}

#[test]
fn provider_ports_and_credentials_are_checked() {
    let manifest =
        manifest_with_provides(serde_json::json!({"x-acme.ledger": {"service": "l", "port": 0}}));
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("x-acme.ledger"));

    let manifest = manifest_with_provides(serde_json::json!({
        "x-acme.ledger": {
            "service": "ledger",
            "port": 8080,
            "credentials": {"issue": ["issue"], "revoke": ["revoke"]},
        },
    }));
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(
        e.to_string()
            .contains("provides.x-acme.ledger.credentials.issue")
    );
}
fn media_source_provider(extra: serde_json::Value) -> Manifest {
    let mut provider = serde_json::json!({
        "service": "sidecar",
        "port": 8090,
        "operations": ["upload", "list"],
        "kinds": ["photo"],
        "credentials": {"issue": ["i", "{name}"], "revoke": ["r", "{name}"]},
    });
    if let serde_json::Value::Object(extra) = extra {
        provider.as_object_mut().unwrap().extend(extra);
    }
    manifest_with_provides(serde_json::json!({"media_source": provider}))
}

#[test]
fn media_source_is_registered_and_requires_credentials() {
    let capability = lookup(wonton_protocol::media::MEDIA_CAPABILITY).unwrap();
    assert!(matches!(capability.credentials, Credentials::Required));
    assert!(!capability.high_privilege);
    assert!(capability.hosted.is_none());
    assert_eq!(wonton_protocol::media::MEDIA_CAPABILITY, "media_source");
}

#[test]
fn media_source_providers_must_declare_credentials() {
    let manifest = manifest_with_provides(serde_json::json!({
        "media_source": {
            "service": "sidecar",
            "port": 8090,
            "operations": ["upload"],
            "kinds": ["photo"],
        },
    }));
    let e = validate(&manifest, &Languages::default()).unwrap_err();
    assert!(e.to_string().contains("media_source"));
    assert!(e.to_string().contains("credentials"));
}

#[test]
fn media_source_providers_must_list_operations_and_kinds() {
    validate(
        &media_source_provider(serde_json::json!({})),
        &Languages::default(),
    )
    .unwrap();

    for field in ["operations", "kinds"] {
        let manifest = media_source_provider(serde_json::json!({field: serde_json::json!([])}));
        let e = validate(&manifest, &Languages::default()).unwrap_err();
        assert!(e.to_string().contains("media_source"), "{e}");
        assert!(e.to_string().contains(field), "{e}");
    }
}

#[test]
fn media_source_may_list_an_operation_this_core_does_not_know() {
    let manifest = media_source_provider(
        serde_json::json!({"operations": ["upload", "transcode"], "kinds": ["photo"]}),
    );
    validate(&manifest, &Languages::default()).unwrap();
}
