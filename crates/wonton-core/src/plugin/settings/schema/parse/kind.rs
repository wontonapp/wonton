//! 属性类型：`type` 的取值落到控件种类，数值和长度边界在解析时校验。

use serde_json::{Map, Value};
use wonton_protocol::SettingsSchemaProblem;

use super::super::super::super::languages::Languages;
use super::super::problems::{invalid_keyword, unsupported};
use super::super::types::Kind;
use super::choice::{multiple_choice, single_choice};

pub(super) fn parse_kind(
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
