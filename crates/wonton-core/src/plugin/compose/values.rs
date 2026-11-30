//! 环境变量、标签等处允许的标量写法与键值列表。

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::languages::Languages;
use crate::l10n::text;

/// 字符串或数字、布尔：compose 允许在环境变量、标签等处写非字符串标量。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Scalar {
    pub fn as_string(&self) -> String {
        match self {
            Self::Str(s) => s.clone(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => f.to_string(),
            Self::Bool(b) => b.to_string(),
        }
    }
}

/// `command`、`entrypoint`、`tmpfs` 等：一个字符串或字符串列表。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum StringOrList {
    One(String),
    Many(Vec<String>),
}

/// `environment`、`labels`：映射或 `KEY=VALUE` 列表。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum KeyValues {
    Map(BTreeMap<String, Option<Scalar>>),
    List(Vec<String>),
}

impl KeyValues {
    /// 展开成键值对。没有值的键（`KEY` 或 `KEY:`）在 compose 里表示“取宿主环境变量”，
    /// 核心不把自己的环境泄露给插件，因此报错。
    pub fn pairs(&self, field: &str, langs: &Languages) -> Result<Vec<(String, String)>, String> {
        let missing = |key: &str| {
            text(
                langs,
                "plugin-install-compose-pair-missing",
                &[("field", field.into()), ("key", key.into())],
            )
        };
        match self {
            Self::Map(map) => map
                .iter()
                .map(|(k, v)| match v {
                    Some(v) => Ok((k.clone(), v.as_string())),
                    None => Err(missing(k)),
                })
                .collect(),
            Self::List(items) => items
                .iter()
                .map(|item| match item.split_once('=') {
                    Some((k, v)) => Ok((k.to_owned(), v.to_owned())),
                    None => Err(missing(item)),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::languages::Languages;

    fn langs() -> Languages {
        Languages::default()
    }

    #[test]
    fn key_values_without_value_are_rejected() {
        let list = KeyValues::List(vec!["A=1".into(), "B".into()]);
        assert!(list.pairs("environment", &langs()).is_err());
        let map: KeyValues =
            serde_json::from_value(serde_json::json!({"A": 1, "B": true})).unwrap();
        assert_eq!(
            map.pairs("environment", &langs()).unwrap(),
            vec![("A".into(), "1".into()), ("B".into(), "true".into())]
        );
    }
}
