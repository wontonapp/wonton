use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use wonton_protocol::{SettingsSchemaProblem, SettingsSchemaProblemKind};

use super::super::super::languages::Languages;
use super::super::super::manifest::{LocalizedText, Manifest};
use super::defaults::check_default;
use super::problems::{invalid_keyword, localized, root_problem, unsupported};
use super::types::{DESCRIPTION, ENUM_TITLES, Field, Kind, MAX_FIELDS, NAME, Schema, TITLE};
use crate::l10n;

/// 解析并校验设置文件。不合格时返回全部问题，按属性顺序。
pub(in crate::plugin::settings) fn parse(
    manifest: &Manifest,
    bytes: &[u8],
    langs: &Languages,
) -> Result<Schema, Vec<SettingsSchemaProblem>> {
    let mut problems = Vec::new();
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            problems.push(SettingsSchemaProblem {
                name: None,
                kind: SettingsSchemaProblemKind::InvalidJson,
                message: l10n::text(langs, "plugin-settings-schema-invalid-json", &[]),
            });
            return Err(problems);
        }
    };
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => {
            problems.push(SettingsSchemaProblem {
                name: None,
                kind: SettingsSchemaProblemKind::InvalidJson,
                message: l10n::text(langs, "plugin-settings-schema-invalid-json", &[]),
            });
            return Err(problems);
        }
    };
    let Some(root) = value.as_object() else {
        problems.push(root_problem(langs, "plugin-settings-schema-object"));
        return Err(problems);
    };
    check_root(root, langs, &mut problems);
    let Some(properties) = root.get("properties").and_then(Value::as_object) else {
        if !problems.iter().any(|p| p.name.is_none()) {
            problems.push(root_problem(langs, "plugin-settings-schema-properties"));
        }
        return Err(problems);
    };
    if properties.len() > MAX_FIELDS {
        problems.push(root_problem(langs, "plugin-settings-schema-too-many"));
    }
    let required = required_names(root, properties, langs, &mut problems);
    let mut fields = Vec::new();
    for (name, schema) in properties {
        let field = match parse_field(manifest, name, schema, required.contains(name), langs) {
            Ok(field) => field,
            Err(problem) => {
                problems.push(problem);
                continue;
            }
        };
        fields.push(field);
    }
    let order = order(root, properties, langs, &mut problems);
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Schema {
        digest: format!(
            "sha256:{}",
            super::super::super::package_files::sha256_hex(bytes)
        ),
        fields,
        required,
        order,
    })
}

fn check_root(
    root: &Map<String, Value>,
    langs: &Languages,
    problems: &mut Vec<SettingsSchemaProblem>,
) {
    for key in root.keys() {
        let allowed = matches!(
            key.as_str(),
            "$schema"
                | "type"
                | "properties"
                | "required"
                | "additionalProperties"
                | "x-wonton-order"
        );
        if !allowed {
            problems.push(unsupported(langs, None, key));
        }
    }
    match root.get("$schema").and_then(Value::as_str) {
        Some("https://json-schema.org/draft/2020-12/schema") => {}
        _ => problems.push(root_problem(langs, "plugin-settings-schema-draft")),
    }
    match root.get("type").and_then(Value::as_str) {
        Some("object") => {}
        _ => problems.push(root_problem(langs, "plugin-settings-schema-object")),
    }
    match root.get("additionalProperties") {
        Some(Value::Bool(false)) => {}
        _ => problems.push(root_problem(langs, "plugin-settings-schema-additional")),
    }
}

fn required_names(
    root: &Map<String, Value>,
    properties: &Map<String, Value>,
    langs: &Languages,
    problems: &mut Vec<SettingsSchemaProblem>,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    match root.get("required") {
        None => {}
        Some(Value::Array(list)) => {
            for item in list {
                match item.as_str() {
                    Some(name) if properties.contains_key(name) => {
                        if !names.insert(name.to_owned()) {
                            problems.push(invalid_keyword(
                                langs,
                                Some(name),
                                "plugin-settings-schema-required-duplicate",
                            ));
                        }
                    }
                    Some(name) => problems.push(invalid_keyword(
                        langs,
                        Some(name),
                        "plugin-settings-schema-required-unknown",
                    )),
                    None => problems.push(invalid_keyword(
                        langs,
                        None,
                        "plugin-settings-schema-required",
                    )),
                }
            }
        }
        Some(_) => problems.push(invalid_keyword(
            langs,
            None,
            "plugin-settings-schema-required",
        )),
    }
    names
}

fn order(
    root: &Map<String, Value>,
    properties: &Map<String, Value>,
    langs: &Languages,
    problems: &mut Vec<SettingsSchemaProblem>,
) -> Vec<String> {
    let Some(value) = root.get("x-wonton-order") else {
        return Vec::new();
    };
    let Some(list) = value.as_array() else {
        problems.push(invalid_keyword(langs, None, "plugin-settings-schema-order"));
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    for item in list {
        match item.as_str() {
            Some(name) if properties.contains_key(name) && seen.insert(name) => {
                order.push(name.to_owned())
            }
            _ => problems.push(invalid_keyword(langs, None, "plugin-settings-schema-order")),
        }
    }
    order
}

fn parse_field(
    manifest: &Manifest,
    name: &str,
    value: &Value,
    required: bool,
    langs: &Languages,
) -> Result<Field, SettingsSchemaProblem> {
    let Some(schema) = value.as_object() else {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-field",
        ));
    };
    if !regex::Regex::new(NAME).expect("固定正则").is_match(name) || name.len() > 64 {
        return Err(SettingsSchemaProblem {
            name: Some(name.to_owned()),
            kind: SettingsSchemaProblemKind::InvalidName,
            message: l10n::text(langs, "plugin-settings-schema-name", &[]),
        });
    }
    if manifest.secrets.contains_key(name) {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-secret-name",
        ));
    }
    if sensitive(schema) {
        return Err(SettingsSchemaProblem {
            name: Some(name.to_owned()),
            kind: SettingsSchemaProblemKind::Sensitive,
            message: l10n::text(langs, "plugin-settings-schema-sensitive", &[]),
        });
    }
    let title = localized(
        schema.get(TITLE),
        langs,
        name,
        SettingsSchemaProblemKind::MissingTitle,
        "plugin-settings-schema-title",
    )?;
    let description = match schema.get(DESCRIPTION) {
        Some(value) => Some(localized(
            Some(value),
            langs,
            name,
            SettingsSchemaProblemKind::InvalidKeyword,
            "plugin-settings-schema-description",
        )?),
        None => None,
    };
    let kind = parse_kind(schema, langs, name)?;
    for key in schema.keys() {
        let allowed = matches!(
            key.as_str(),
            "type"
                | "enum"
                | "items"
                | "minimum"
                | "maximum"
                | "minLength"
                | "maxLength"
                | "pattern"
                | "default"
                | "uniqueItems"
                | TITLE
                | DESCRIPTION
                | ENUM_TITLES
        );
        if !allowed {
            return Err(unsupported(langs, Some(name), key));
        }
    }
    let default = match schema.get("default") {
        Some(value) => {
            check_default(value, &kind, langs, name)?;
            Some(value.clone())
        }
        None => None,
    };
    let _ = required;
    Ok(Field {
        name: name.to_owned(),
        title,
        description,
        kind,
        default,
    })
}

fn sensitive(schema: &Map<String, Value>) -> bool {
    matches!(schema.get("writeOnly"), Some(Value::Bool(true)))
        || matches!(schema.get("x-wonton-secret"), Some(Value::Bool(true)))
        || schema.get("format").and_then(Value::as_str) == Some("password")
}

fn parse_kind(
    schema: &Map<String, Value>,
    langs: &Languages,
    name: &str,
) -> Result<Kind, SettingsSchemaProblem> {
    let Some(Value::String(kind)) = schema.get("type") else {
        return Err(invalid_keyword(
            langs,
            Some(name),
            "plugin-settings-schema-type",
        ));
    };
    match kind.as_str() {
        "boolean" => Ok(Kind::Toggle),
        "integer" => Ok(Kind::Integer {
            min: integer(schema.get("minimum"), langs, name)?,
            max: integer(schema.get("maximum"), langs, name)?,
        }),
        "number" => Ok(Kind::Decimal {
            min: decimal(schema.get("minimum"), langs, name)?,
            max: decimal(schema.get("maximum"), langs, name)?,
        }),
        "string" => match schema.get("enum") {
            Some(Value::Array(values)) => single_choice(schema, values, langs, name),
            Some(_) => Err(invalid_keyword(
                langs,
                Some(name),
                "plugin-settings-schema-enum",
            )),
            None => Ok(Kind::Text {
                min_length: length(schema.get("minLength"), langs, name)?,
                max_length: length(schema.get("maxLength"), langs, name)?,
                pattern: match schema.get("pattern") {
                    Some(Value::String(pattern)) => {
                        regex::Regex::new(pattern).map_err(|_| {
                            invalid_keyword(langs, Some(name), "plugin-settings-schema-pattern")
                        })?;
                        Some(pattern.clone())
                    }
                    Some(_) => {
                        return Err(invalid_keyword(
                            langs,
                            Some(name),
                            "plugin-settings-schema-pattern",
                        ));
                    }
                    None => None,
                },
            }),
        },
        "array" => multiple_choice(schema, langs, name),
        _ => Err(unsupported(langs, Some(name), "type")),
    }
}

fn integer(
    value: Option<&Value>,
    langs: &Languages,
    name: &str,
) -> Result<Option<i64>, SettingsSchemaProblem> {
    match value {
        None => Ok(None),
        Some(value) => value
            .as_i64()
            .map(Some)
            .ok_or_else(|| invalid_keyword(langs, Some(name), "plugin-settings-schema-bound")),
    }
}

fn decimal(
    value: Option<&Value>,
    langs: &Languages,
    name: &str,
) -> Result<Option<String>, SettingsSchemaProblem> {
    match value {
        None => Ok(None),
        Some(value) => value
            .as_f64()
            .filter(|number| number.is_finite())
            .map(|number| Some(number.to_string()))
            .ok_or_else(|| invalid_keyword(langs, Some(name), "plugin-settings-schema-bound")),
    }
}

fn length(
    value: Option<&Value>,
    langs: &Languages,
    name: &str,
) -> Result<Option<u32>, SettingsSchemaProblem> {
    match value {
        None => Ok(None),
        Some(value) => value
            .as_u64()
            .and_then(|number| u32::try_from(number).ok())
            .map(Some)
            .ok_or_else(|| invalid_keyword(langs, Some(name), "plugin-settings-schema-length")),
    }
}

fn single_choice(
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

fn multiple_choice(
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
