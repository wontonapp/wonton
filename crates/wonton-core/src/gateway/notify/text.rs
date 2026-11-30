//! 文字处理：把任意 JSON 拍平成可读文本、取标签、压成一行，按上限检查长度并截断。

use serde_json::Value;

/// `title` 是一句话，`body` 是一段话。
pub(super) const MAX_TITLE: usize = 120;
pub(super) const MAX_BODY: usize = 2000;
/// 上游的字段名里能当标题的，按这个顺序找。
const TITLE_KEYS: [&str; 4] = ["title", "subject", "name", "summary"];
/// 已经在上面取过值的键：拍平的正文里不再重复。
const USED_KEYS: [&str; 9] = [
    "title", "subject", "body", "message", "text", "level", "priority", "path", "tags",
];
/// 头部带来的标签最多留几个。
const MAX_TAGS: usize = 10;

/// 把任意 JSON 拍成“键: 值”行；数组里的标量并成一行，对象和混合数组按层展开。
pub(super) fn render(value: &Value, prefix: &str, lines: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                if prefix.is_empty() && USED_KEYS.contains(&key.as_str()) {
                    continue;
                }
                let key = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                render(value, &key, lines);
            }
        }
        Value::Array(items)
            if items
                .iter()
                .all(|item| !item.is_object() && !item.is_array()) =>
        {
            let joined = items
                .iter()
                .filter_map(scalar)
                .collect::<Vec<_>>()
                .join("、");
            if !joined.is_empty() {
                lines.push(line(prefix, &joined));
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                render(item, &format!("{prefix}[{index}]"), lines);
            }
        }
        other => {
            if let Some(text) = scalar(other) {
                lines.push(line(prefix, &text));
            }
        }
    }
}

fn line(prefix: &str, value: &str) -> String {
    if prefix.is_empty() {
        value.to_owned()
    } else {
        format!("{prefix}: {value}")
    }
}

/// 标量的可读形式；空串和 null 没有。
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        Value::String(_) | Value::Null => None,
        other => Some(other.to_string()),
    }
}

/// 从任意层找一个能当标题的字段，先找到先用。
pub(super) fn find_title(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => TITLE_KEYS
            .iter()
            .find_map(|key| match map.get(*key) {
                Some(Value::String(text)) if !text.trim().is_empty() => Some(one_line(text)),
                _ => None,
            })
            .or_else(|| map.values().find_map(find_title)),
        Value::Array(items) => items.iter().find_map(find_title),
        _ => None,
    }
}

pub(super) fn tags_of(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str())
            .flat_map(split_tags)
            .collect(),
        Value::String(text) => split_tags(text),
        _ => Vec::new(),
    }
}

pub(super) fn split_tags(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .take(MAX_TAGS)
        .map(str::to_owned)
        .collect()
}

/// 标题是一行：换行和连续的空白并成一个空格。
pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn check_len(
    text: Option<String>,
    max: usize,
    name: &str,
) -> Result<Option<String>, String> {
    match text {
        Some(text) if text.chars().count() > max => Err(format!("{name} 最多 {max} 个字符")),
        text => Ok(text),
    }
}

/// 超长的上游内容截断到上限，末尾留省略号。
pub(super) fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
