//! 选项：单选和多选的取值表、去重，以及可选的选项标题。

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use wonton_protocol::{SettingsSchemaProblem, SettingsSchemaProblemKind};

use super::super::super::super::languages::Languages;
use super::super::super::super::manifest::LocalizedText;
use super::super::problems::{invalid_keyword, localized, unsupported};
use super::super::types::{ENUM_TITLES, Kind};

pub(super) fn single_choice(
    schema: &Map<String, Value>,
    values: &[Value],
    langs: &Languages,
    name: &str,
) -> Result<Kind, SettingsSchemaProblem> {
    let values = strings(values, langs, name)?;
    let titles = enum_titles(schema.get(ENUM_TITLES), &values, langs, name)?;
    Ok(Kind::Choice {
        values,
        titles,
        multiple: false,
    })
}

pub(super) fn multiple_choice(
    schema: &Map<String, Value>,
    langs: &Languages,
    name: &str,
) -> Result<Kind, SettingsSchemaProblem> {
    let Some(Value::Object(items)) = schema.get("items") else {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-items",
        ));
    };
    if items.get("type").and_then(Value::as_str) != Some("string") {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-items",
        ));
    }
    for key in items.keys() {
        if !matches!(key.as_str(), "type" | "enum") {
            return Err(unsupported(langs, Some(name), key));
        }
    }
    if schema.get("uniqueItems") != Some(&Value::Bool(true)) {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-unique",
        ));
    }
    let Some(Value::Array(values)) = items.get("enum") else {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-enum",
        ));
    };
    let values = strings(values, langs, name)?;
    let titles = enum_titles(schema.get(ENUM_TITLES), &values, langs, name)?;
    Ok(Kind::Choice {
        values,
        titles,
        multiple: true,
    })
}

fn strings(
    values: &[Value],
    langs: &Languages,
    name: &str,
) -> Result<Vec<String>, SettingsSchemaProblem> {
    if values.is_empty() {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-enum",
        ));
    }
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        let Some(value) = value.as_str() else {
            return Err(invalid_keyword(
                langs,
                Some(name),
                "plugin-settings-schema-enum",
            ));
        };
        if out.iter().any(|seen| seen == value) {
            return Err(invalid_keyword(
                langs,
                Some(name),
                "plugin-settings-schema-enum-duplicate",
            ));
        }
        out.push(value.to_owned());
    }
    Ok(out)
}

fn enum_titles(
    value: Option<&Value>,
    values: &[String],
    langs: &Languages,
    name: &str,
) -> Result<BTreeMap<String, LocalizedText>, SettingsSchemaProblem> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let Some(map) = value.as_object() else {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-enum-titles",
        ));
    };
    let mut titles = BTreeMap::new();
    for key in map.keys() {
        if !values.iter().any(|value| value == key) {
            return Err(invalid_keyword(
                langs,
                Some(name),
                "plugin-settings-schema-enum-titles",
            ));
        }
    }
    for value in values {
        let Some(title) = map.get(value) else {
            continue;
        };
        titles.insert(
            value.clone(),
            localized(
                Some(title),
                langs,
                name,
                SettingsSchemaProblemKind::InvalidKeyword,
                "plugin-settings-schema-enum-titles",
            )?,
        );
    }
    Ok(titles)
}
