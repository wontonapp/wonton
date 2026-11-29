//! 清单的 `spec` 下限：新字段、新取值、新变量和能力依赖都要报出位置和该升到的版本；表要和核心支持的
//! 版本、照规范手抄的期望清单一致。
//!
//! 各行为分在同名子模块，共用的清单和服务夹具留在这里。

use serde_json::{Value, json};

use crate::plugin::spec_floor::{Added, TABLE, problems};
use crate::plugin::store_info::SPEC_VERSION;

#[path = "spec_floor_tests/capabilities.rs"]
mod capabilities;
#[path = "spec_floor_tests/compose_fields.rs"]
mod compose_fields;
#[path = "spec_floor_tests/devices_and_remote.rs"]
mod devices_and_remote;
#[path = "spec_floor_tests/fields.rs"]
mod fields;
#[path = "spec_floor_tests/install.rs"]
mod install;
#[path = "spec_floor_tests/roles.rs"]
mod roles;
#[path = "spec_floor_tests/secrets.rs"]
mod secrets;
#[path = "spec_floor_tests/table.rs"]
mod table;
#[path = "spec_floor_tests/variables.rs"]
mod variables;
#[path = "spec_floor_tests/webui_health.rs"]
mod webui_health;

fn document(spec: &str, manifest: Value, service: Value) -> Value {
    let mut x_wonton = json!({"spec": spec, "id": "app.test", "permissions": []});
    x_wonton
        .as_object_mut()
        .unwrap()
        .extend(manifest.as_object().unwrap().clone());
    json!({"services": {"web": service}, "x-wonton": x_wonton})
}

fn plain() -> Value {
    json!({"image": "nginx"})
}

fn healthchecked() -> Value {
    json!({"image": "nginx", "healthcheck": {"test": ["CMD", "true"]}})
}
