//! 各行为子模块共用的清单和最小服务夹具。

use serde_json::{Value, json};

pub(super) fn document(spec: &str, manifest: Value, service: Value) -> Value {
    let mut x_wonton = json!({"spec": spec, "id": "app.test", "permissions": []});
    x_wonton
        .as_object_mut()
        .unwrap()
        .extend(manifest.as_object().unwrap().clone());
    json!({"services": {"web": service}, "x-wonton": x_wonton})
}

pub(super) fn plain() -> Value {
    json!({"image": "nginx"})
}

pub(super) fn healthchecked() -> Value {
    json!({"image": "nginx", "healthcheck": {"test": ["CMD", "true"]}})
}
