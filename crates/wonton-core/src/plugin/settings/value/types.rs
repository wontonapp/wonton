//! 值的类型和上限，以及 App 给的值和存着的 JSON 的互转。

use std::collections::BTreeMap;

use serde_json::Value;
use wonton_protocol::SettingValue;

/// 整份生效值序列化后的上限。
pub(crate) const MAX_VALUES_BYTES: usize = 64 << 10;
/// 单个字符串的上限。
pub(crate) const MAX_STRING_BYTES: usize = 8 << 10;
/// 一个字符串数组的上限。
pub(crate) const MAX_ITEMS: usize = 64;

pub(crate) type Values = BTreeMap<String, Value>;

/// App 给的值转成 JSON。`Other`（App 不认识）为 `None`。
pub(super) fn from_setting(value: &SettingValue) -> Option<Value> {
    match value {
        SettingValue::Flag { value } => Some(Value::Bool(*value)),
        SettingValue::Integer { value } => Some((*value).into()),
        SettingValue::Decimal { value } => value.parse::<f64>().ok().map(Value::from),
        SettingValue::Text { value } => Some(Value::String(value.clone())),
        SettingValue::Texts { value } => Some(Value::Array(
            value.iter().cloned().map(Value::String).collect(),
        )),
        SettingValue::Other => None,
    }
}

/// 存着的 JSON 转回 App 的值类型；字段已经不在了也照转，让壳能看到旧值。
pub(super) fn to_setting(value: &Value) -> SettingValue {
    match value {
        Value::Bool(value) => SettingValue::Flag { value: *value },
        Value::Number(number) => match number.as_i64() {
            Some(value) => SettingValue::Integer { value },
            None => SettingValue::Decimal {
                value: number.to_string(),
            },
        },
        Value::String(value) => SettingValue::Text {
            value: value.clone(),
        },
        Value::Array(items) => SettingValue::Texts {
            value: items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect(),
        },
        _ => SettingValue::Other,
    }
}
