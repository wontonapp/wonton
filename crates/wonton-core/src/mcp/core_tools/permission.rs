use std::sync::Arc;

use rmcp::model::{CallToolResult, JsonObject};
use serde_json::{Value, json};
use wonton_protocol::SecretValues;

use super::super::audience::Subject;
use super::super::{Bus, Caller, Outcome, ToolFailure, cards};
use super::args::required;
use crate::bot_activity::Guard;
use crate::l10n;
use crate::plugin::PluginId;
use crate::plugin::manifest::Permission;

/// 开关一项可选权限的参数和现状检查：装没装、有没有把这项权限声明成可选。
async fn checked_permission(
    bus: &Bus,
    args: &JsonObject,
) -> Result<
    (
        PluginId,
        Permission,
        bool,
        wonton_protocol::PermissionLine,
        String,
    ),
    ToolFailure,
> {
    let id = required(args, "id")?;
    let id = PluginId::parse(id).map_err(|e| ToolFailure::new("invalid_input", e.to_string()))?;
    let enabled = args
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or_else(|| ToolFailure::new("invalid_input", "enabled 要是 true 或 false"))?;
    let permission = required(args, "permission")?
        .parse::<Permission>()
        .map_err(|e| ToolFailure::new("invalid_input", e.to_string()))?;
    let view = bus
        .plugins
        .list()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| ToolFailure::new("not_installed", format!("没有装 {id}")))?;
    let line = bus
        .plugins
        .installed_detail(&id, &bus.plugins.owner_languages())
        .ok_or_else(|| ToolFailure::new("internal_error", format!("{id} 的详情读不到")))?
        .permissions
        .into_iter()
        .find(|line| line.permission == permission.to_string() && line.optional)
        .ok_or_else(|| {
            ToolFailure::new(
                "invalid_input",
                format!("{id} 没有把 {permission} 声明成可选"),
            )
        })?;
    Ok((id, permission, enabled, line, cards::text(&view.title)))
}

/// 开关一项可选权限（ADR-0057）：敏感管理操作始终确认。
pub(super) async fn set_permission(
    bus: &Arc<Bus>,
    caller: &Caller,
    name: &str,
    args: JsonObject,
    activity: Guard,
) -> CallToolResult {
    let value = Value::Object(args.clone());
    if let Err(failure) = bus.require_plugin_install(caller) {
        return bus.deny(caller, name, &value, &failure);
    }
    let checked = checked_permission(bus, &args).await;
    let (id, permission, enabled, line, title) = match checked {
        Ok(found) => found,
        Err(failure) => return bus.deny(caller, name, &value, &failure),
    };
    let langs = bus.card_languages(caller, Subject::PluginAdmin);
    let highest = line.risk == Some(wonton_protocol::PermissionRisk::Highest);
    let bot = crate::plugin::store::OpenedBy::Bot {
        plugin_id: caller.id.to_string(),
        title: caller.name.clone(),
    };
    let run = {
        let (id, title, langs) = (id.clone(), title.clone(), langs.clone());
        move |bus: Arc<Bus>,
              _secrets: SecretValues,
              _settings: wonton_protocol::SettingValues,
              _devices: Vec<String>| async move {
            match bus
                .plugins
                .set_plugin_permission(
                    id.clone(),
                    permission.clone(),
                    enabled,
                    bot,
                    langs.clone(),
                )
                .await
            {
                Ok(_) => Outcome::ok(
                    json!({"id": id.to_string(), "permission": permission.to_string(), "enabled": enabled})
                        .to_string(),
                    l10n::text(&langs, "chat-permission-done", &[("title", title.into())]),
                ),
                Err(e) => Outcome::failed(
                    e.kind(),
                    l10n::text(
                        &langs,
                        "chat-permission-failed",
                        &[("id", id.to_string().into()), ("error", e.to_string().into())],
                    ),
                ),
            }
        }
    };
    let draft = cards::set_permission(&caller.name, &title, &line, enabled, highest, &langs);
    bus.confirmed(caller, name, value, (draft, activity), run)
        .await
}
