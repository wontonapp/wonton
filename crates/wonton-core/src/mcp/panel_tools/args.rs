use rmcp::model::JsonObject;
use serde_json::Value;
use url::Url;
use wonton_protocol::{PanelScope, TabRef};

use super::super::{Bus, ToolFailure, cards};
use super::context::BotContext;
use crate::plugin::PluginId;

pub fn target(args: &JsonObject) -> Result<String, ToolFailure> {
    match args.get("target").and_then(Value::as_str) {
        None | Some("room") => Ok("room".to_owned()),
        Some("main") => Ok("main".to_owned()),
        Some(other) => Err(ToolFailure::new(
            "invalid_input",
            format!("target 只能是 room 或 main，拿到 {other}"),
        )),
    }
}

pub fn scope_of(context: &BotContext, target: &str) -> PanelScope {
    if target == "main" {
        PanelScope::Main
    } else {
        PanelScope::Room {
            room_id: context.room.clone(),
        }
    }
}

/// 参数里的页面：必须正好给一种，插件页和资源要装在、跑着。
pub fn page(bus: &Bus, args: &JsonObject) -> Result<(TabRef, String), ToolFailure> {
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let kinds = ["url", "resource_uri"]
        .iter()
        .filter(|key| text(key).is_some_and(|value| !value.trim().is_empty()))
        .count()
        + usize::from(text("path").is_some());
    if kinds != 1 {
        return Err(ToolFailure::new(
            "invalid_input",
            "页面要给 url、resource_uri，或 plugin 加 path，只给一种",
        ));
    }
    if let Some(url) = text("url") {
        return url_page(url);
    }
    let Some(id) = text("plugin") else {
        return Err(ToolFailure::new("invalid_input", "要给提供页面的 plugin"));
    };
    let plugin = PluginId::parse(id)
        .map_err(|_| ToolFailure::new("invalid_input", format!("插件 ID 不对：{id}")))?;
    let title = bus
        .plugins
        .title(&plugin)
        .map(|title| cards::text(&title))
        .unwrap_or_else(|| plugin.to_string());
    if let Some(uri) = text("resource_uri") {
        let uri = uri.trim();
        if !uri.starts_with("ui://") {
            return Err(ToolFailure::new(
                "invalid_input",
                format!("resource_uri 要以 ui:// 开头，拿到 {uri}"),
            ));
        }
        if !bus.plugins.mcp_servers().iter().any(|s| s.id == plugin) {
            return Err(ToolFailure::new(
                "source_unavailable",
                format!("插件 {plugin} 没有在运行的 MCP 服务，界面调不出来"),
            ));
        }
        return Ok((
            TabRef::UiResource {
                plugin_id: plugin.as_str().to_owned(),
                resource_uri: uri.to_owned(),
            },
            title,
        ));
    }
    let path = text("path").unwrap_or_default().trim();
    if !bus.plugins.has_webui(&plugin) {
        return Err(ToolFailure::new(
            "not_found",
            format!("插件 {plugin} 没有网页，钉不了插件里的页"),
        ));
    }
    let path = if path.is_empty() || path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    Ok((
        TabRef::PluginPath {
            plugin_id: plugin.as_str().to_owned(),
            path,
        },
        title,
    ))
}

/// 取消钉页时只按参数算出页面，不要求插件还装着、跑着：停了也要能拿掉。
pub fn locate(args: &JsonObject) -> Result<TabRef, ToolFailure> {
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    if let Some(url) = text("url") {
        return Ok(url_page(url)?.0);
    }
    let Some(plugin_id) = text("plugin") else {
        return Err(ToolFailure::new("invalid_input", "要给页面"));
    };
    if let Some(uri) = text("resource_uri") {
        return Ok(TabRef::UiResource {
            plugin_id: plugin_id.to_owned(),
            resource_uri: uri.trim().to_owned(),
        });
    }
    let path = text("path").unwrap_or_default().trim();
    let path = if path.is_empty() || path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    Ok(TabRef::PluginPath {
        plugin_id: plugin_id.to_owned(),
        path,
    })
}

fn url_page(url: &str) -> Result<(TabRef, String), ToolFailure> {
    let parsed = Url::parse(url.trim())
        .map_err(|_| ToolFailure::new("invalid_input", format!("网址不对：{url}")))?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return Err(ToolFailure::new(
            "invalid_input",
            format!("只收 https:// 网址，拿到 {url}"),
        ));
    }
    let title = parsed.host_str().unwrap_or(url).to_owned();
    Ok((
        TabRef::Url {
            url: parsed.to_string(),
        },
        title,
    ))
}
