//! 逐项校验候选值：不认识的字段、类型和约束、必填和大小。

use serde_json::Value;
use wonton_protocol::{SettingsFieldError, SettingsFieldProblemKind};

use super::super::super::languages::Languages;
use super::super::schema::{Field, Kind, Schema};
use super::types::{MAX_ITEMS, MAX_STRING_BYTES, MAX_VALUES_BYTES, Values};
use crate::l10n;

/// 校验一份候选值：不认识的字段、类型和约束、必填和大小。返回按属性顺序的问题。
pub(crate) fn validate(
    schema: &Schema,
    values: &Values,
    langs: &Languages,
) -> Vec<SettingsFieldError> {
    let mut errors = Vec::new();
    for name in values.keys() {
        if !schema.fields.iter().any(|field| &field.name == name) {
            errors.push(field_error(
                name,
                SettingsFieldProblemKind::UnknownField,
                langs,
                "plugin-settings-value-unknown-field",
                &[],
            ));
        }
    }
    for field in &schema.fields {
        let value = values.get(&field.name);
        if value.is_none() && schema.required.contains(&field.name) {
            errors.push(field_error(
                &field.name,
                SettingsFieldProblemKind::Missing,
                langs,
                "plugin-settings-value-missing",
                &[],
            ));
            continue;
        }
        let Some(value) = value else {
            continue;
        };
        check_value(field, value, langs, &mut errors);
    }
    if errors.is_empty() {
        check_size(values, langs, &mut errors);
    }
    errors
}

pub(super) fn field_error(
    name: &str,
    kind: SettingsFieldProblemKind,
    langs: &Languages,
    id: &'static str,
    args: &[(&str, wonton_l10n::Arg<'_>)],
) -> SettingsFieldError {
    SettingsFieldError {
        name: name.to_owned(),
        kind,
        message: l10n::text(langs, id, args),
    }
}

fn check_value(
    field: &Field,
    value: &Value,
    langs: &Languages,
    errors: &mut Vec<SettingsFieldError>,
) {
    let name = &field.name;
    let mut bad = |kind, id: &'static str, args: &[(&str, wonton_l10n::Arg<'_>)]| {
        errors.push(field_error(name, kind, langs, id, args));
    };
    match &field.kind {
        Kind::Toggle => {
            if !value.is_boolean() {
                bad(
                    SettingsFieldProblemKind::WrongType,
                    "plugin-settings-value-wrong-type",
                    &[("type", "boolean".into())],
                );
            }
        }
        Kind::Integer { min, max } => check_integer(value, *min, *max, &mut bad),
        Kind::Decimal { min, max } => {
            check_decimal(value, min.as_deref(), max.as_deref(), &mut bad)
        }
        Kind::Text {
            min_length,
            max_length,
            pattern,
        } => check_text(
            value,
            *min_length,
            *max_length,
            pattern.as_deref(),
            &mut bad,
        ),
        Kind::Choice {
            values, multiple, ..
        } => check_choice(value, values, *multiple, &mut bad),
    }
}

/// 整数要真是整数，min/max 都比了才算数。
fn check_integer<'a>(
    value: &'a Value,
    min: Option<i64>,
    max: Option<i64>,
    bad: &mut impl FnMut(SettingsFieldProblemKind, &'static str, &[(&'a str, wonton_l10n::Arg<'a>)]),
) {
    let Some(number) = value.as_i64() else {
        bad(
            SettingsFieldProblemKind::WrongType,
            "plugin-settings-value-wrong-type",
            &[("type", "integer".into())],
        );
        return;
    };
    if min.is_some_and(|min| number < min) {
        bad(
            SettingsFieldProblemKind::BelowMinimum,
            "plugin-settings-value-below-minimum",
            &[("min", min.unwrap().to_string().into())],
        );
    }
    if max.is_some_and(|max| number > max) {
        bad(
            SettingsFieldProblemKind::AboveMaximum,
            "plugin-settings-value-above-maximum",
            &[("max", max.unwrap().to_string().into())],
        );
    }
}

/// 小数要真是数，min/max 按字面量解析，解析不了就当没有。
fn check_decimal<'a>(
    value: &'a Value,
    min: Option<&'a str>,
    max: Option<&'a str>,
    bad: &mut impl FnMut(SettingsFieldProblemKind, &'static str, &[(&'a str, wonton_l10n::Arg<'a>)]),
) {
    let Some(number) = value.as_f64() else {
        bad(
            SettingsFieldProblemKind::WrongType,
            "plugin-settings-value-wrong-type",
            &[("type", "number".into())],
        );
        return;
    };
    if min.is_some_and(|min| number < min.parse().unwrap_or_default()) {
        bad(
            SettingsFieldProblemKind::BelowMinimum,
            "plugin-settings-value-below-minimum",
            &[("min", min.into())],
        );
    }
    if max.is_some_and(|max| number > max.parse().unwrap_or_default()) {
        bad(
            SettingsFieldProblemKind::AboveMaximum,
            "plugin-settings-value-above-maximum",
            &[("max", max.into())],
        );
    }
}

/// 文字要真是字符串，长度按字符数，pattern 是插件自己声明的正则。
fn check_text<'a>(
    value: &'a Value,
    min_length: Option<u32>,
    max_length: Option<u32>,
    pattern: Option<&'a str>,
    bad: &mut impl FnMut(SettingsFieldProblemKind, &'static str, &[(&'a str, wonton_l10n::Arg<'a>)]),
) {
    let Some(text) = value.as_str() else {
        bad(
            SettingsFieldProblemKind::WrongType,
            "plugin-settings-value-wrong-type",
            &[("type", "string".into())],
        );
        return;
    };
    let length = text.chars().count() as u32;
    if let Some(min) = min_length.filter(|min| length < *min) {
        bad(
            SettingsFieldProblemKind::TooShort,
            "plugin-settings-value-too-short",
            &[("min", min.to_string().into())],
        );
    }
    if let Some(max) = max_length.filter(|max| length > *max) {
        bad(
            SettingsFieldProblemKind::TooLong,
            "plugin-settings-value-too-long",
            &[("max", max.to_string().into())],
        );
    }
    if let Some(pattern) = pattern
        && let Ok(regex) = regex::Regex::new(pattern)
        && !regex.is_match(text)
    {
        bad(
            SettingsFieldProblemKind::Pattern,
            "plugin-settings-value-pattern",
            &[],
        );
    }
}

/// 选项里的值必须在清单列出的 values 里；多选还要去重、每项都是字符串。
fn check_choice<'a>(
    value: &'a Value,
    values: &'a [String],
    multiple: bool,
    bad: &mut impl FnMut(SettingsFieldProblemKind, &'static str, &[(&'a str, wonton_l10n::Arg<'a>)]),
) {
    if !multiple {
        if !value
            .as_str()
            .is_some_and(|text| values.iter().any(|value| value == text))
        {
            bad(
                SettingsFieldProblemKind::NotInOptions,
                "plugin-settings-value-not-in-options",
                &[],
            );
        }
        return;
    }
    let Some(items) = value.as_array() else {
        bad(
            SettingsFieldProblemKind::WrongType,
            "plugin-settings-value-wrong-type",
            &[("type", "array".into())],
        );
        return;
    };
    let mut seen = std::collections::BTreeSet::new();
    for item in items {
        match item.as_str() {
            Some(text) if !seen.insert(text) => {
                bad(
                    SettingsFieldProblemKind::DuplicateItems,
                    "plugin-settings-value-duplicate",
                    &[],
                );
            }
            Some(text) if !values.iter().any(|value| value == text) => {
                bad(
                    SettingsFieldProblemKind::NotInOptions,
                    "plugin-settings-value-not-in-options",
                    &[],
                );
            }
            Some(_) => {}
            None => bad(
                SettingsFieldProblemKind::WrongType,
                "plugin-settings-value-wrong-type",
                &[("type", "string".into())],
            ),
        }
    }
}

fn check_size(values: &Values, langs: &Languages, errors: &mut Vec<SettingsFieldError>) {
    let mut total = 0usize;
    for (name, value) in values {
        let bytes = serde_json::to_vec(value).map_or(0, |bytes| bytes.len());
        total += bytes + name.len();
        match value {
            Value::String(text) if text.len() > MAX_STRING_BYTES => errors.push(field_error(
                name,
                SettingsFieldProblemKind::TooLong,
                langs,
                "plugin-settings-value-string-too-big",
                &[("max", MAX_STRING_BYTES.to_string().into())],
            )),
            Value::Array(items) if items.len() > MAX_ITEMS => errors.push(field_error(
                name,
                SettingsFieldProblemKind::TooLong,
                langs,
                "plugin-settings-value-array-too-big",
                &[("max", MAX_ITEMS.to_string().into())],
            )),
            _ => {}
        }
    }
    if total > MAX_VALUES_BYTES {
        errors.push(field_error(
            "",
            SettingsFieldProblemKind::TooLong,
            langs,
            "plugin-settings-value-too-big",
            &[("max", MAX_VALUES_BYTES.to_string().into())],
        ));
    }
}
