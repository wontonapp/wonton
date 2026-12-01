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

pub(super) async fn uninstall(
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
    let langs = bus.card_languages(caller, Subject::PluginAdmin);
    let checked = required(&args, "id").and_then(|id| {
        let id =
            PluginId::parse(id).map_err(|e| ToolFailure::new("invalid_input", e.to_string()))?;
        let view = bus
            .plugins
            .list()
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| ToolFailure::new("not_installed", format!("没有装 {id}")))?;
        if id == caller.id {
            return Err(ToolFailure::new("invalid_input", "不能卸载自己"));
        }
        if bus.plugins.is_bundled_system(&id) {
            return Err(ToolFailure::new(
                "unsupported",
                format!("{id} 是随核心带的系统插件，不能卸载"),
            ));
        }
        Ok((id, langs.pick_owned(&view.title)))
    });
    let (id, title) = match checked {
        Ok(found) => found,
        Err(failure) => return bus.deny(caller, name, &value, &failure),
    };
    let purge = args
        .get("delete_data")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let draft = cards::uninstall(&caller.name, &title, purge, &value, &langs);
    let run = move |bus: Arc<Bus>,
                    _secrets: SecretValues,
                    _settings: wonton_protocol::SettingValues,
                    _devices: Vec<String>| async move {
        match bus
            .plugins
            .uninstall_detached(
                id.clone(),
                purge,
                Vec::new(),
                true,
                bus.plugins.owner_languages(),
            )
            .await
        {
            Ok(report) => {
                let message = if report.data_removed {
                    l10n::text(
                        &langs,
                        "chat-uninstall-done-purge",
                        &[("title", title.as_str().into())],
                    )
                } else {
                    l10n::text(
                        &langs,
                        "chat-uninstall-done-keep",
                        &[("title", title.as_str().into())],
                    )
                };
                let result = json!({"uninstalled": id, "report": report});
                Outcome::ok(result.to_string(), message)
            }
            Err(e) => Outcome::failed(
                e.kind(),
                l10n::text(
                    &langs,
                    "chat-uninstall-failed",
                    &[
                        ("id", id.as_str().into()),
                        ("kind", e.kind().into()),
                        ("error", e.to_string().into()),
                    ],
                ),
            ),
        }
    };
    bus.confirmed(caller, name, value, (draft, activity), run)
        .await
}
