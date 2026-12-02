//! 解析入口：解码 JSON、检查根、逐项解析属性，再核对顺序并算摘要。

use serde_json::Value;
use wonton_protocol::{SettingsSchemaProblem, SettingsSchemaProblemKind};

use super::super::super::super::languages::Languages;
use super::super::super::super::manifest::Manifest;
use super::super::problems::root_problem;
use super::super::types::{MAX_FIELDS, Schema};
use super::field::parse_field;
use super::root::{check_root, order, required_names};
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
            super::super::super::super::package_files::sha256_hex(bytes)
        ),
        fields,
        required,
        order,
    })
}
