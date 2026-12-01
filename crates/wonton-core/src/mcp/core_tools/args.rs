use rmcp::model::JsonObject;
use serde_json::Value;

use super::super::ToolFailure;

pub(super) fn required<'a>(args: &'a JsonObject, key: &str) -> Result<&'a str, ToolFailure> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ToolFailure::new("invalid_input", format!("缺少参数 {key}")))
}
