//! 从载荷里读出草稿：自己那套 `{title, body, level, path}` 优先，其余从 ntfy、Gotify 的写法里取；
//! 一个能读的字段都没有时把整段 JSON 拍平成正文，纯文本把第一行当标题。

use serde_json::{Map, Value};
use wonton_protocol::NoticeLevel;

use super::body::{Draft, Headers};
use super::text::{MAX_BODY, MAX_TITLE, check_len, find_title, one_line, render, tags_of};

/// 从 JSON 里读：自己的字段优先，其余从上游的写法里取；一个能读的字段都没有时把整段 JSON 拍平成正文。
pub(super) fn read_json(value: &Value, headers: Headers) -> Result<Draft, String> {
    let ntfy_scale = headers.priority.is_some();
    let mut draft = Draft {
        level: headers
            .priority
            .map(|priority| priority_level(priority, true)),
        tags: headers.tags,
        ..Default::default()
    };
    if let Value::Object(map) = value {
        draft.title = explicit_title(map)?;
        draft.body = explicit_body(map)?;
        draft.level = level(map, ntfy_scale)?.or(draft.level);
        draft.path = field(map, &["path"])?;
        if let Some(tags) = map.get("tags") {
            draft.tags.extend(tags_of(tags));
        }
    }
    let mut lines = Vec::new();
    render(value, "", &mut lines);
    if draft.title.is_none() {
        draft.title = find_title(value);
    }
    match &draft.body {
        None => {
            // 正文要自己拍平：第一行当标题，剩下的才是正文。
            if draft.title.is_none() && !lines.is_empty() {
                draft.title = Some(lines.remove(0));
            }
            if !lines.is_empty() {
                draft.body = Some(lines.join("\n"));
            }
        }
        Some(body) if draft.title.is_none() => {
            let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
            draft.title = Some(one_line(first)).filter(|title| !title.is_empty());
            draft.body = Some(rest.trim().to_owned()).filter(|rest| !rest.is_empty());
        }
        Some(_) => {}
    }
    Ok(draft)
}

/// 纯文本载荷（ntfy 的写法）：`Title` 头是标题，没有时第一行当标题、剩下的当正文。
pub(super) fn read_text(bytes: &[u8], headers: Headers) -> Result<Draft, String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    let mut draft = Draft {
        level: headers
            .priority
            .map(|priority| priority_level(priority, true)),
        tags: headers.tags,
        ..Default::default()
    };
    match headers.title {
        Some(title) => {
            draft.title = Some(one_line(&title)).filter(|title| !title.is_empty());
            draft.body = Some(text.to_owned()).filter(|text| !text.is_empty());
        }
        None => {
            let (title, body) = text.split_once('\n').unwrap_or((text, ""));
            draft.title = Some(one_line(title)).filter(|title| !title.is_empty());
            draft.body = Some(body.trim().to_owned()).filter(|body| !body.is_empty());
        }
    }
    Ok(draft)
}

/// 自己格式的标题：压成一行，超长算错。
fn explicit_title(map: &Map<String, Value>) -> Result<Option<String>, String> {
    let title = field(map, &["title", "subject"])?;
    let title = title
        .map(|title| one_line(&title))
        .filter(|title| !title.is_empty());
    check_len(title, MAX_TITLE, "title")
}

/// 自己格式的正文：超长算错。
fn explicit_body(map: &Map<String, Value>) -> Result<Option<String>, String> {
    let body = field(map, &["body", "message", "text"])?;
    let body = body.filter(|body| !body.trim().is_empty());
    check_len(body, MAX_BODY, "body")
}

/// 取一个字符串字段：没有或空串是 `None`，不是字符串是错误。
fn field(map: &Map<String, Value>, names: &[&str]) -> Result<Option<String>, String> {
    for name in names {
        match map.get(*name) {
            None | Some(Value::Null) => {}
            Some(Value::String(text)) if text.trim().is_empty() => {}
            Some(Value::String(text)) => return Ok(Some(text.clone())),
            Some(_) => return Err(format!("{name} 要是字符串")),
        }
    }
    Ok(None)
}

/// 级别：自己格式的 `level`，或上游的 `priority`（ntfy 是 1–5，Gotify 是 0–10）。
fn level(map: &Map<String, Value>, ntfy_scale: bool) -> Result<Option<NoticeLevel>, String> {
    if let Some(name) = field(map, &["level"])? {
        return named_level(&name).map(Some);
    }
    match map.get("priority") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(name)) => named_level(name).map(Some),
        Some(Value::Number(number)) => Ok(number
            .as_u64()
            .map(|priority| priority_level(priority, ntfy_scale))),
        Some(_) => Err("priority 要是数字或级别名".to_owned()),
    }
}

fn named_level(name: &str) -> Result<NoticeLevel, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "info" | "low" | "min" | "default" | "normal" => Ok(NoticeLevel::Info),
        "warning" | "high" => Ok(NoticeLevel::Warning),
        "critical" | "max" | "urgent" => Ok(NoticeLevel::Critical),
        _ => Err("level 只能是 info、warning、critical（上游的 low、high、max 也行）".to_owned()),
    }
}

fn priority_level(priority: u64, ntfy_scale: bool) -> NoticeLevel {
    if ntfy_scale {
        match priority {
            0..=3 => NoticeLevel::Info,
            4 => NoticeLevel::Warning,
            _ => NoticeLevel::Critical,
        }
    } else {
        match priority {
            0..=7 => NoticeLevel::Info,
            8..=9 => NoticeLevel::Warning,
            _ => NoticeLevel::Critical,
        }
    }
}
