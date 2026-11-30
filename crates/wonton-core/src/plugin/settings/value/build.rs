//! 安装和写请求的值：显式值叠在默认值或当前值上，再校验。

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
use wonton_protocol::{SettingValue, SettingsFieldError, SettingsFieldProblemKind};

use super::super::super::languages::Languages;
use super::super::schema::Schema;
use super::defaults::defaults;
use super::types::{Values, from_setting};
use super::validate::{field_error, validate};

/// 按 Schema 的 `default` 和一组显式值拼出安装要用的值；必填项缺了也是问题。
pub(crate) fn initial(
    schema: &Schema,
    given: &HashMap<String, SettingValue>,
    langs: &Languages,
) -> Result<Values, Vec<SettingsFieldError>> {
    let mut values = BTreeMap::new();
    let mut errors = Vec::new();
    for (name, value) in given {
        match from_setting(value) {
            Some(value) => {
                values.insert(name.clone(), value);
            }
            None => errors.push(field_error(
                name,
                SettingsFieldProblemKind::Other,
                langs,
                "plugin-settings-value-unknown-type",
                &[],
            )),
        }
    }
    defaults(schema, &mut values);
    if errors.is_empty() {
        errors = validate(schema, &values, langs);
    }
    if errors.is_empty() {
        Ok(values)
    } else {
        Err(errors)
    }
}

/// 写请求叠在当前值上的结果。`null` 是清空这一项、回到默认值。
pub(crate) fn merged(
    schema: &Schema,
    current: &Values,
    update: &HashMap<String, Option<SettingValue>>,
    langs: &Languages,
) -> Result<Values, Vec<SettingsFieldError>> {
    let mut values: BTreeMap<String, Value> = current
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let mut errors = Vec::new();
    for (name, value) in update {
        match value {
            None => {
                values.remove(name);
            }
            Some(value) => match from_setting(value) {
                Some(value) => {
                    values.insert(name.clone(), value);
                }
                None => errors.push(field_error(
                    name,
                    SettingsFieldProblemKind::Other,
                    langs,
                    "plugin-settings-value-unknown-type",
                    &[],
                )),
            },
        }
    }
    defaults(schema, &mut values);
    if errors.is_empty() {
        errors = validate(schema, &values, langs);
    }
    if errors.is_empty() {
        Ok(values)
    } else {
        Err(errors)
    }
}
