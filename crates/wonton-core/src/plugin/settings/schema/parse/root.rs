//! 根上的约定：只认列出的关键字、固定的 JSON Schema 草案和版本，以及 `required`、`x-wonton-order` 的写法。

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use wonton_protocol::SettingsSchemaProblem;

use super::super::super::super::languages::Languages;
use super::super::problems::{invalid_keyword, root_problem, unsupported};

pub(super) fn check_root(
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

pub(super) fn required_names(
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

pub(super) fn order(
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
