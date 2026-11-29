//! Compose 服务字段、权限，以及什么都不新时的放行。

use super::*;

#[test]
fn compose_fields_and_permissions_count_too() {
    let manifest = json!({"permissions": ["plugins.health"]});
    let service = json!({"image": "nginx", "cap_drop": ["ALL"], "network_mode": "service:db"});
    let found = problems(&document("0.6", manifest, service));
    for place in [
        "permission plugins.health",
        "services.web.cap_drop",
        "services.web.network_mode",
    ] {
        assert!(
            found.iter().any(|p| p.contains(place)),
            "{place}: {found:?}"
        );
    }
    assert_eq!(found.len(), 3, "{found:?}");
}

/// 0.6 的核心要 `security.opt` 权限才收 `security_opt`；申请了权限的写法 0.6 就认得。
#[test]
fn no_new_privileges_needs_the_newer_spec_only_without_the_permission() {
    let service = json!({"image": "nginx", "security_opt": ["no-new-privileges:false"]});
    assert_eq!(
        problems(&document("0.6", json!({}), service.clone())).len(),
        1
    );
    let with_permission = json!({"permissions": ["security.opt"]});
    assert!(problems(&document("0.6", with_permission, service)).is_empty());
}

#[test]
fn a_manifest_that_uses_nothing_new_passes_under_any_spec() {
    let manifest = json!({"webui": {"service": "web", "port": 80}});
    assert!(problems(&document("0.5", manifest, healthchecked())).is_empty());
}
