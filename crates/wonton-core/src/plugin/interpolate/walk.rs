//! 对 JSON 值里的所有字符串做插值（只处理值，不处理键，与 compose 一致），错误带上字段路径。

use serde_json::Value;

use super::InterpolateError;
use super::eval::interpolate;
use super::{UsedVars, Vars};

/// 对 JSON 值里的所有字符串做插值（只处理值，不处理键，与 compose 一致）。
pub fn interpolate_value(
    value: &mut Value,
    vars: &Vars,
    used: &mut UsedVars,
) -> Result<(), InterpolateError> {
    walk(value, vars, used, &mut String::new())
}

/// `path` 是从插值起点到当前值的路径：映射的键用 `.` 连，序列的下标写成 `[n]`。
fn walk(
    value: &mut Value,
    vars: &Vars,
    used: &mut UsedVars,
    path: &mut String,
) -> Result<(), InterpolateError> {
    match value {
        Value::String(text) => {
            *text = interpolate(text, vars, used).map_err(|e| e.with_path(path))?;
            Ok(())
        }
        Value::Array(items) => items.iter_mut().enumerate().try_for_each(|(i, item)| {
            let mark = path.len();
            path.push('[');
            path.push_str(&i.to_string());
            path.push(']');
            let result = walk(item, vars, used, path);
            path.truncate(mark);
            result
        }),
        Value::Object(map) => map.iter_mut().try_for_each(|(key, item)| {
            let mark = path.len();
            if !path.is_empty() {
                path.push('.');
            }
            path.push_str(key);
            let result = walk(item, vars, used, path);
            path.truncate(mark);
            result
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}
