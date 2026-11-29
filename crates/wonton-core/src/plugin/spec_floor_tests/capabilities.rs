//! 能力依赖（`requires` / `wants`）和 `provides` 条目。

use super::*;

#[test]
fn capability_dependencies_need_spec_0_11_including_models() {
    for field in ["requires", "wants"] {
        for capability in ["models", "torrent_client", "x-acme.ledger"] {
            let manifest = json!({field: [capability]});
            assert_eq!(
                problems(&document("0.10", manifest.clone(), plain())).len(),
                1,
                "{field}: {capability}"
            );
            assert!(problems(&document("0.11", manifest, plain())).is_empty());
        }
        let manifest = json!({field: []});
        assert_eq!(
            problems(&document("0.10", manifest.clone(), plain())).len(),
            1
        );
        assert!(problems(&document("0.11", manifest, plain())).is_empty());
    }
}

#[test]
fn every_generic_provider_needs_spec_0_11_without_raising_legacy_provider_floors() {
    let mut manifest = json!({"provides": {
        "models": {"service": "web", "port": 80},
        "egress_proxy": {"service": "web", "port": 80}
    }});
    assert!(problems(&document("0.10", manifest.clone(), plain())).is_empty());
    for (index, capability) in ["torrent_client", "x-acme.ledger"].into_iter().enumerate() {
        manifest["provides"][capability] = json!({"service": "web", "port": 80});
        assert_eq!(
            problems(&document("0.10", manifest.clone(), plain())).len(),
            index + 1
        );
        assert!(problems(&document("0.11", manifest.clone(), plain())).is_empty());
    }
}

#[test]
fn dedicated_provider_fields_keep_their_original_spec_floors() {
    let models = json!({"provides": {"models": {"service": "web", "port": 80}}});
    assert!(problems(&document("0.6", models.clone(), plain())).is_empty());
    let mut with_commands = models;
    with_commands["provides"]["models"]["providers"] = json!({"list": ["list"]});
    let egress = json!({"provides": {"egress_proxy": {"service": "web", "port": 80}}});
    for manifest in [with_commands, egress] {
        assert_eq!(
            problems(&document("0.6", manifest.clone(), plain())).len(),
            1
        );
        assert!(problems(&document("0.7", manifest, plain())).is_empty());
    }
}

#[test]
fn media_source_lists_need_0_16() {
    let manifest = json!({
        "provides": {
            "media_source": {
                "service": "sidecar",
                "port": 8090,
                "operations": ["upload"],
                "kinds": ["photo"],
                "credentials": {"issue": ["i", "{name}"], "revoke": ["r", "{name}"]},
            },
        },
    });
    let found = problems(&document("0.15", manifest.clone(), plain()));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].contains("provides.media_source.operations"),
        "{found:?}"
    );
    assert!(
        found[1].contains("provides.media_source.kinds"),
        "{found:?}"
    );
    assert!(problems(&document("0.16", manifest, plain())).is_empty());
}

#[test]
fn media_browse_needs_0_17() {
    let manifest = json!({
        "provides": {
            "media_source": {
                "service": "sidecar",
                "port": 8090,
                "operations": ["playback"],
                "kinds": ["audio"],
                "browse": "opensubsonic",
                "credentials": {"issue": ["i", "{name}"], "revoke": ["r", "{name}"]},
            },
        },
    });
    let found = problems(&document("0.16", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("provides.media_source.browse"),
        "{found:?}"
    );
    assert!(problems(&document("0.17", manifest, plain())).is_empty());
}
