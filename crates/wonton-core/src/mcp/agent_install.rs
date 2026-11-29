//! Agent 从 outbox 装和更新自己写的插件（ADR-0033 的“Agent 写插件：从聊天到底栏”）：
//! `wonton__install_plugin` 的 `dir`。`id` 路径也在这里：判定、卡片（最高级多一张）和执行共用，
//! 走的是官方安装/升级的同一层（`install_detached`、`upgrade_upload`），不另写第二套。

mod install;
mod prepare;
mod report;
mod update;

use std::sync::Arc;

use rmcp::model::{CallToolResult, JsonObject};
use serde_json::Value;

use super::{Bus, Caller, ToolFailure};
use crate::bot_activity::Guard;

pub(super) async fn install(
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
    let id = args.get("id").and_then(Value::as_str);
    let dir = args.get("dir").and_then(Value::as_str);
    match (id, dir) {
        (Some(_), Some(_)) | (None, None) => bus.deny(
            caller,
            name,
            &value,
            &ToolFailure::new(
                "invalid_input",
                "invalid_input：id 和 dir 必须且只能给一个：官方索引里的用 id，自己写的用 dir",
            ),
        ),
        (Some(id), None) => prepare::official(bus, caller, name, &value, id, activity).await,
        (None, Some(dir)) => prepare::from_dir(bus, caller, name, &value, dir, activity).await,
    }
}
