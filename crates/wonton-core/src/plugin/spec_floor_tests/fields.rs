//! 清单字段各自的 `spec` 下限。

use super::*;

#[test]
fn a_newer_field_under_an_older_spec_names_the_field_and_the_version() {
    let manifest =
        json!({"webui": {"service": "web", "port": 80, "oidc": {"post_logout_paths": ["/bye"]}}});
    let found = problems(&document("0.6", manifest.clone(), healthchecked()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("x-wonton.webui.oidc.post_logout_paths"),
        "{found:?}"
    );
    assert!(found[0].contains("\"0.7\""), "{found:?}");
    assert!(problems(&document("0.7", manifest, healthchecked())).is_empty());
}

#[test]
fn setup_needs_spec_0_11() {
    let manifest = json!({"setup": {"zh": "把公钥加到宿主", "en": "Add the key"}});
    let found = problems(&document("0.10", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("x-wonton.setup"), "{found:?}");
    assert!(problems(&document("0.11", manifest, plain())).is_empty());
}

#[test]
fn a_license_url_needs_spec_0_14() {
    let manifest = json!({
        "license": "LicenseRef-Acme-Eula",
        "license_url": "https://example.com/eula",
    });
    let found = problems(&document("0.13", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("x-wonton.license_url"), "{found:?}");
    assert!(problems(&document("0.14", manifest, plain())).is_empty());
}

#[test]
fn plugin_forms_require_spec_0_10() {
    for (field, manifest) in [
        ("x-wonton.runtime", json!({"runtime": "compose"})),
        (
            "x-wonton.agent.skills.mount",
            json!({"agent": {"skills": {"mount": "/opt/wonton/skills"}}}),
        ),
    ] {
        let found = problems(&document("0.9", manifest.clone(), plain()));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(field), "{found:?}");
        assert!(found[0].contains("spec \"0.10\""), "{found:?}");
        assert!(problems(&document("0.10", manifest, plain())).is_empty());
    }
}

#[test]
fn tunnel_ports_need_0_11() {
    let manifest = json!({"tunnel": {"ports": [{"service": "web", "port": 1024}]}});
    assert_eq!(
        problems(&document("0.10", manifest.clone(), plain())).len(),
        1
    );
    assert!(problems(&document("0.11", manifest, plain())).is_empty());
}

/// 规范 0.12 的 `x-wonton.settings`：表里一直没有，低 `spec` 的清单不报。
#[test]
fn settings_need_spec_0_12() {
    let manifest = json!({"settings": {"budget": {"type": "number"}}});
    let found = problems(&document("0.11", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("x-wonton.settings"), "{found:?}");
    assert!(problems(&document("0.12", manifest, plain())).is_empty());
}

#[test]
fn a_widget_needs_spec_0_14() {
    let manifest =
        json!({"webui": {"service": "web", "port": 80}, "matrix_widget": {"url": "/room"}});
    let found = problems(&document("0.13", manifest.clone(), healthchecked()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("x-wonton.matrix_widget"), "{found:?}");
    assert!(problems(&document("0.14", manifest, healthchecked())).is_empty());
}

#[test]
fn a_subtitle_needs_spec_0_17() {
    let manifest = json!({"subtitle": {"zh": "电影下载", "en": "Movie downloads"}});
    let found = problems(&document("0.16", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("x-wonton.subtitle"), "{found:?}");
    assert!(problems(&document("0.17", manifest, plain())).is_empty());
}

#[test]
fn agent_models_needs_0_17() {
    let manifest = json!({
        "kind": "agent",
        "agent": {"protocol": "matrix", "models": {"service": "web", "command": ["models"]}},
    });
    let found = problems(&document("0.16", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("agent.models"), "{found:?}");
    assert!(problems(&document("0.17", manifest, plain())).is_empty());
}

/// 0.16 起 `models` 只走能力依赖：写在 `permissions` 里报错并给出改法，0.15 及更早照收。
#[test]
fn permission_models_is_retired_from_0_16() {
    let manifest = json!({"permissions": ["models"]});
    let found = problems(&document("0.16", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("permission models"), "{found:?}");
    assert!(found[0].contains("wants: [models]"), "{found:?}");
    assert!(problems(&document("0.15", manifest, plain())).is_empty());
}

#[test]
fn clients_needs_spec_0_14() {
    let manifest = json!({
        "permissions": ["network.clients"],
        "clients": {"tcp": [{"service": "web", "port": 22, "name": "ssh"}]}
    });
    let found = problems(&document("0.13", manifest.clone(), plain()));
    assert!(
        found.iter().any(|p| p.contains("x-wonton.clients")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|p| p.contains("permission network.clients")),
        "{found:?}"
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(problems(&document("0.14", manifest, plain())).is_empty());
}
