//! 把 Schema 的默认值补进候选值。

use std::collections::BTreeMap;

use serde_json::Value;

use super::super::schema::Schema;

/// 把 Schema 的默认值补进候选值。
pub(crate) fn defaults(schema: &Schema, values: &mut BTreeMap<String, Value>) {
    for field in &schema.fields {
        if let (None, Some(default)) = (values.get(&field.name), &field.default) {
            values.insert(field.name.clone(), default.clone());
        }
    }
}
