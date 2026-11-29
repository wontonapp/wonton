//! 核心替没有健康检查的 `webui` 服务代探测：什么时候要报 `spec`、什么时候不报。

use super::*;

#[test]
fn automatic_webui_health_requires_spec_0_15_without_an_effective_compose_check() {
    let manifest = json!({"webui": {"service": "web", "port": 80}});
    for check in [
        Value::Null,
        json!({"disable": true, "test": ["CMD", "true"]}),
        json!({"test": ["NONE"]}),
        json!({"test": []}),
        json!({"test": ""}),
        json!({"interval": "30s"}),
    ] {
        let mut service = plain();
        service["healthcheck"] = check;
        assert_eq!(
            problems(&document("0.14", manifest.clone(), service.clone())).len(),
            1
        );
        assert!(problems(&document("0.15", manifest.clone(), service)).is_empty());
    }
}

#[test]
fn existing_compose_and_explicit_webui_health_keep_their_spec_floors() {
    let manifest = json!({"webui": {"service": "web", "port": 80}});
    for test in [json!(["CMD", "true"]), json!("true")] {
        let mut service = plain();
        service["healthcheck"] = json!({"test": test});
        assert!(problems(&document("0.6", manifest.clone(), service)).is_empty());
    }
    let manifest = json!({"webui": {"service": "web", "port": 80, "health": "/health"}});
    assert_eq!(
        problems(&document("0.12", manifest.clone(), plain())).len(),
        1
    );
    assert!(problems(&document("0.13", manifest, plain())).is_empty());
}

#[test]
fn automatic_webui_health_only_counts_resident_compose_web_services() {
    let manifest = json!({"webui": {"service": "web", "port": 80}});
    for runtime in ["static_web", "link", "remote_mcp"] {
        let mut manifest = manifest.clone();
        manifest["runtime"] = json!(runtime);
        assert!(problems(&document("0.14", manifest, plain())).is_empty());
    }
    let mut one_shot = plain();
    one_shot["restart"] = json!("no");
    assert!(problems(&document("0.14", manifest.clone(), one_shot)).is_empty());
    let mut doc = document("0.14", manifest.clone(), plain());
    doc["services"]["app"] = json!({
        "image": "nginx",
        "depends_on": {"web": {"condition": "service_completed_successfully"}}
    });
    assert!(problems(&doc).is_empty());
    doc["services"] = json!({"sidecar": {"image": "nginx"}});
    assert!(problems(&doc).is_empty());
    let mut doc = document("0.14", manifest, plain());
    doc["x-wonton"]["runtime"] = json!("compose");
    assert_eq!(problems(&doc).len(), 1);
}
