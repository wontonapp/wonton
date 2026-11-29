use serde_json::Value;
use wonton_protocol::{SettingsSchemaProblem, SettingsSchemaProblemKind};

use super::super::super::languages::Languages;
use super::types::Kind;
use crate::l10n;

impl Kind {
    /// 用来自己校验默认值的属性 Schema。
    fn single(&self) -> Value {
        match self {
            Self::Toggle => serde_json::json!({"type": "boolean"}),
            Self::Integer { min, max } => {
                let mut schema = serde_json::json!({"type": "integer"});
                if let Some(min) = min {
                    schema["minimum"] = (*min).into();
                }
                if let Some(max) = max {
                    schema["maximum"] = (*max).into();
                }
                schema
            }
            Self::Decimal { min, max } => {
                let mut schema = serde_json::json!({"type": "number"});
                if let Some(min) = min {
                    schema["minimum"] = serde_json::json!(to_number(min));
                }
                if let Some(max) = max {
                    schema["maximum"] = serde_json::json!(to_number(max));
                }
                schema
            }
            Self::Text {
                min_length,
                max_length,
                pattern,
            } => {
                let mut schema = serde_json::json!({"type": "string"});
                if let Some(min) = min_length {
                    schema["minLength"] = (*min).into();
                }
                if let Some(max) = max_length {
                    schema["maxLength"] = (*max).into();
                }
                if let Some(pattern) = pattern {
                    schema["pattern"] = pattern.clone().into();
                }
                schema
            }
            Self::Choice {
                values, multiple, ..
            } => {
                let items = serde_json::json!({"type": "string", "enum": values});
                if *multiple {
                    serde_json::json!({"type": "array", "items": items, "uniqueItems": true})
                } else {
                    items
                }
            }
        }
    }
}

fn to_number(raw: &str) -> f64 {
    raw.parse().unwrap_or_default()
}

pub(super) fn check_default(
    value: &Value,
    kind: &Kind,
    langs: &Languages,
    name: &str,
) -> Result<(), SettingsSchemaProblem> {
    let schema = kind.single();
    if !jsonschema::draft202012::is_valid(&schema, value) {
        return Err(SettingsSchemaProblem {
            name: Some(name.to_owned()),
            kind: SettingsSchemaProblemKind::InvalidDefault,
            message: l10n::text(langs, "plugin-settings-schema-default", &[]),
        });
    }
    Ok(())
}
