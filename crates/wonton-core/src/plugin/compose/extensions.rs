//! 去掉 compose 的 `x-` 扩展字段。

use serde_json::Value;

/// 去掉对象里 `x-` 开头的扩展字段（compose 规范允许在任意层级出现）。
pub fn strip_extensions(value: &mut Value) {
    if let Value::Object(map) = value {
        map.retain(|key, _| !key.starts_with("x-"));
    }
}
