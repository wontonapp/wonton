//! 读请求体：`application/json` 按 JSON 读，其余整段当纯文本；带 JSON 内容类型但解析不了的也当纯文本。
//! 上游的 `Title`、`Priority`、`Tags` 头在这里认出来，交给载荷解析。

use axum::body::to_bytes;
use axum::extract::Request;
use axum::http::{HeaderMap, header};
use serde_json::Value;
use wonton_protocol::{NoticeLevel, PluginNotice};

use super::compose::notice;
use super::payload::{read_json, read_text};
use super::text::split_tags;
use crate::gateway::Gateway;
use crate::plugin::PluginId;

/// 请求体的上限（ADR-0047）。
const MAX_BYTES: usize = 16 * 1024;

/// 读请求体的结果：要么是一条通知，要么是载荷不合法的原因。
pub(super) enum Read {
    Notice(PluginNotice),
    Invalid(String),
}

/// 读请求体：`application/json` 按 JSON 读，其余整段当纯文本；带 JSON 内容类型但解析不了的也当纯文本。
pub(super) async fn read_request(gateway: &Gateway, id: &PluginId, req: Request) -> Read {
    let (parts, body) = req.into_parts();
    let headers = Headers::read(&parts.headers);
    let json = parts
        .headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.to_ascii_lowercase().starts_with("application/json"));
    let bytes = match to_bytes(body, MAX_BYTES).await {
        Ok(bytes) => bytes,
        Err(e) => {
            return Read::Invalid(format!(
                "请求体读不了（上限 {} KiB）：{e}",
                MAX_BYTES / 1024
            ));
        }
    };
    let draft = match json.then(|| serde_json::from_slice::<Value>(&bytes).ok()) {
        Some(Some(value)) => read_json(&value, headers),
        Some(None) => read_text(&bytes, headers),
        None => read_text(&bytes, headers),
    };
    match draft.and_then(|draft| notice(gateway, id, draft)) {
        Ok(notice) => Read::Notice(notice),
        Err(message) => Read::Invalid(message),
    }
}

/// 上报的载荷里能对上 ntfy、Gotify 的同义字段。
#[derive(Default)]
pub(super) struct Headers {
    pub(super) title: Option<String>,
    /// ntfy 的优先级：1 最低，5 最高。
    pub(super) priority: Option<u64>,
    pub(super) tags: Vec<String>,
}

impl Headers {
    /// 值读不出来就当没有：这些头是上游客户端写的，不该让整条通知失败。
    pub(super) fn read(headers: &HeaderMap) -> Self {
        // `to_str` 只收可见 ASCII；中文标题按 UTF-8 解。
        let first = |names: &[&str]| {
            names.iter().find_map(|name| {
                let text = String::from_utf8_lossy(headers.get(*name)?.as_bytes());
                let text = text.trim().to_owned();
                (!text.is_empty()).then_some(text)
            })
        };
        Self {
            title: first(&["title", "x-title"]),
            priority: first(&["priority", "x-priority"]).and_then(|value| value.parse().ok()),
            tags: first(&["tags", "x-tags"])
                .map(|tags| split_tags(&tags))
                .unwrap_or_default(),
        }
    }
}

/// 载荷里读出来的内容，还没检查必填和长度。
#[derive(Default)]
pub(super) struct Draft {
    pub(super) title: Option<String>,
    pub(super) body: Option<String>,
    pub(super) level: Option<NoticeLevel>,
    pub(super) path: Option<String>,
    pub(super) tags: Vec<String>,
}
