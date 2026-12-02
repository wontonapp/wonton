//! 单个属性：名字、与密钥表冲突、敏感标记、标题和说明、类型、认得出的关键字与默认值。

use serde_json::{Map, Value};
use wonton_protocol::{SettingsSchemaProblem, SettingsSchemaProblemKind};

use super::super::super::super::languages::Languages;
use super::super::super::super::manifest::Manifest;
use super::super::defaults::check_default;
use super::super::problems::{invalid_keyword, localized, unsupported};
use super::super::types::{DESCRIPTION, ENUM_TITLES, Field, NAME, TITLE};
use super::kind::parse_kind;
use crate::l10n;

pub(super) fn parse_field(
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
