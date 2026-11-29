//! 按用户区分的 `webui` 写法：角色归属、代登录模板和访客。

use super::*;

#[test]
fn role_fields_require_0_13() {
    for webui in [
        json!({"service": "web", "port": 80, "accounts": "per_user"}),
        json!({"service": "web", "port": 80, "oidc": {"redirect_paths": ["/cb"], "admin_groups": ["admin"]}}),
        json!({"service": "web", "port": 80, "oidc": {"redirect_paths": ["/cb"],
            "role_claim": {"name": "immich_role", "admin": "admin", "user": "user"}}}),
    ] {
        let manifest = json!({ "webui": webui });
        let found = problems(&document("0.12", manifest.clone(), healthchecked()));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(problems(&document("0.13", manifest, healthchecked())).is_empty());
    }
}

#[test]
fn guests_needs_spec_0_14() {
    let manifest = json!({"webui": {"service": "web", "port": 80, "guests": true}});
    let found = problems(&document("0.13", manifest.clone(), healthchecked()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("x-wonton.webui.guests"), "{found:?}");
    assert!(problems(&document("0.14", manifest, healthchecked())).is_empty());
}

#[test]
fn proxy_role_templates_require_0_9_in_headers_and_cookies_only() {
    for kind in ["headers", "cookies"] {
        let manifest = json!({"webui": {"proxy": {(kind): {
            "identity": "prefix.{role}",
            "username": "{user}",
            "secret": "{secret:role}",
            "literal": "role"
        }}}});
        for version in ["0.7", "0.8"] {
            assert_eq!(
                problems(&document(version, manifest.clone(), plain())).len(),
                1
            );
        }
        assert!(problems(&document("0.9", manifest, plain())).is_empty());
    }
    let manifest = json!({"webui": {"proxy": {"headers": {
        "username": "{user}", "secret": "{secret:role}", "literal": "role"
    }}}});
    assert!(problems(&document("0.8", manifest, plain())).is_empty());
}
