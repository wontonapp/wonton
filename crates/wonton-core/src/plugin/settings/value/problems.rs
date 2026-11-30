//! 表单里当前值过不了 Schema 的问题，按字段索引。

use std::collections::BTreeMap;

use super::super::super::languages::Languages;
use super::super::schema::Schema;
use super::types::Values;
use super::validate::validate;

/// 表单里当前值过不了 Schema 的问题，按字段索引。
pub(crate) fn problems(
    values: &Values,
    langs: &Languages,
    schema: &Schema,
) -> BTreeMap<String, wonton_protocol::SettingsFieldProblem> {
    validate(schema, values, langs)
        .into_iter()
        .map(|error| {
            (
                error.name,
                wonton_protocol::SettingsFieldProblem {
                    kind: error.kind,
                    message: error.message,
                },
            )
        })
        .collect()
}
