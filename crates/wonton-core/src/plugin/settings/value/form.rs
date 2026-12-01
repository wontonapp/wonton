//! 表单的形状：字段顺序、标题和选项标题、当前值、默认值和问题。

use wonton_protocol::{SettingValue, SettingsForm};

use super::super::super::languages::Languages;
use super::super::schema::{Field, Kind, Schema};
use super::problems::problems;
use super::types::{Values, to_setting};

/// 字段顺序：先按 `x-wonton-order`，其余按属性名。
pub(super) fn ordered_fields(schema: &Schema) -> Vec<&Field> {
    let mut fields: Vec<&Field> = schema
        .order
        .iter()
        .filter_map(|name| schema.fields.iter().find(|field| &field.name == name))
        .collect();
    for field in &schema.fields {
        if !fields.iter().any(|seen| seen.name == field.name) {
            fields.push(field);
        }
    }
    fields
}

/// 表单的形状（不含值和服务）：标题和选项标题按请求语言选好。
pub(crate) fn form(schema: &Schema, values: &Values, langs: &Languages) -> SettingsForm {
    let problems = problems(values, langs, schema);
    let fields = ordered_fields(schema)
        .into_iter()
        .map(|field| {
            let (kind, default) = kind(field, langs);
            wonton_protocol::PluginSettingField {
                name: field.name.clone(),
                title: langs.pick_owned(&field.title),
                description: field
                    .description
                    .as_ref()
                    .map(|text| langs.pick_owned(text)),
                required: schema.required.contains(&field.name),
                kind,
                value: values.get(&field.name).map(to_setting),
                default,
                services: Vec::new(),
                problem: problems.get(&field.name).cloned(),
            }
        })
        .collect();
    SettingsForm { fields }
}

fn kind(
    field: &Field,
    langs: &Languages,
) -> (wonton_protocol::PluginSettingKind, Option<SettingValue>) {
    use wonton_protocol::{PluginSettingKind as Out, PluginSettingOption};
    let default = field.default.as_ref().map(to_setting);
    let kind = match &field.kind {
        Kind::Toggle => Out::Toggle,
        Kind::Integer { min, max } => Out::Integer {
            min: *min,
            max: *max,
        },
        Kind::Decimal { min, max } => Out::Decimal {
            min: min.clone(),
            max: max.clone(),
        },
        Kind::Text {
            min_length,
            max_length,
            pattern,
        } => Out::Text {
            min_length: *min_length,
            max_length: *max_length,
            pattern: pattern.clone(),
        },
        Kind::Choice {
            values,
            titles,
            multiple,
        } => Out::Choice {
            options: values
                .iter()
                .map(|value| PluginSettingOption {
                    value: SettingValue::Text {
                        value: value.clone(),
                    },
                    title: titles
                        .get(value)
                        .map(|title| langs.pick_owned(title))
                        .unwrap_or_else(|| value.clone()),
                })
                .collect(),
            multiple: *multiple,
        },
    };
    (kind, default)
}
