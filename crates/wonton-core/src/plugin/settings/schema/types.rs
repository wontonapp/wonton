use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::super::super::manifest::LocalizedText;

/// 属性名最长 64，一份 Schema 最多 64 项。
pub(super) const MAX_FIELDS: usize = 64;
/// 属性名：小写字母开头，小写字母、数字和下划线。
pub(super) const NAME: &str = r"^[a-z][a-z0-9_]*$";
pub(super) const TITLE: &str = "x-wonton-title";
pub(super) const DESCRIPTION: &str = "x-wonton-description";
pub(super) const ENUM_TITLES: &str = "x-wonton-enum-titles";

/// 解析好的设置 Schema。
#[derive(Debug)]
pub(crate) struct Schema {
    /// 设置文件内容的 sha256，写请求带回来核对。
    pub(crate) digest: String,
    pub(crate) fields: Vec<Field>,
    pub(crate) required: BTreeSet<String>,
    /// `x-wonton-order` 列的显示顺序。
    pub(crate) order: Vec<String>,
}

/// 一项设置。
#[derive(Debug)]
pub(crate) struct Field {
    pub(crate) name: String,
    pub(crate) title: LocalizedText,
    pub(crate) description: Option<LocalizedText>,
    pub(crate) kind: Kind,
    pub(crate) default: Option<Value>,
}

#[derive(Debug)]
pub(crate) enum Kind {
    Toggle,
    Integer {
        min: Option<i64>,
        max: Option<i64>,
    },
    Decimal {
        min: Option<String>,
        max: Option<String>,
    },
    Text {
        min_length: Option<u32>,
        max_length: Option<u32>,
        pattern: Option<String>,
    },
    Choice {
        values: Vec<String>,
        titles: BTreeMap<String, LocalizedText>,
        multiple: bool,
    },
}
