//! 合成一条通知：补标题和级别、查网页；插件的显示名。

use wonton_protocol::{NoticeLevel, PluginNotice};

use super::body::Draft;
use super::text::{MAX_BODY, MAX_TITLE, fit};
use crate::gateway::Gateway;
use crate::mcp::card_text;
use crate::plugin::{PluginId, validate_path};

/// 合成一条通知：补标题、查网页；自己填的字段已经查过长度，从载荷里取来的截断。
pub(super) fn notice(
    gateway: &Gateway,
    id: &PluginId,
    draft: Draft,
) -> Result<PluginNotice, String> {
    let title = draft
        .title
        .map(|title| fit(&title, MAX_TITLE))
        .unwrap_or_else(|| "通知".to_owned());
    let mut body = draft.body.map(|body| fit(&body, MAX_BODY));
    if !draft.tags.is_empty() {
        let tags = draft
            .tags
            .iter()
            .map(|tag| fit(tag, 40))
            .collect::<Vec<_>>()
            .join("、");
        let text = body.get_or_insert_default();
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&format!("标签：{tags}"));
        body = body.map(|body| fit(&body, MAX_BODY));
    }
    let path = match draft.path {
        None => None,
        Some(p) if p.trim().is_empty() => None,
        Some(p) => {
            if let Some(problem) = validate_path("path", &p) {
                return Err(problem);
            }
            if !gateway.plugins.has_webui(id) {
                return Err("path：这个插件没有网页，通知不能带 path".to_owned());
            }
            Some(p)
        }
    };
    Ok(PluginNotice {
        plugin_id: id.to_string(),
        plugin_name: String::new(),
        level: draft.level.unwrap_or(NoticeLevel::Info),
        title,
        body,
        path,
    })
}

/// 插件的显示名：清单的 title，中文优先（同确认卡片）；没有时用 ID。
pub(super) fn display_name(gateway: &Gateway, id: &PluginId) -> String {
    gateway
        .plugins
        .title(id)
        .as_ref()
        .map(card_text)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| id.to_string())
}
