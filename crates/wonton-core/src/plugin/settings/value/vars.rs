//! 注入用的变量值。

use std::collections::BTreeMap;

use serde_json::Value;

use super::super::setting_var;
use super::types::Values;

/// 注入用的变量值：字符串原样，布尔 `true`/`false`，数字十进制，多选是 JSON 数组文本。
pub(crate) fn vars(values: &Values) -> BTreeMap<String, String> {
    values
        .iter()
        .map(|(name, value)| {
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Bool(value) => value.to_string(),
                Value::Number(number) => number.to_string(),
                Value::Array(_) => value.to_string(),
                _ => String::new(),
            };
            (setting_var(name), text)
        })
        .collect()
}
