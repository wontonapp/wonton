//! 按工具名分发到各自的处理函数。

use rmcp::model::{CallToolResult, JsonObject};
use serde_json::Value;

use super::ask::ask;
use super::cards::{confirm, notify, recap};
use super::manage::{cancel, update, wait};
use super::present::present;
use crate::mcp::{Bus, Caller, ToolFailure};

pub(crate) async fn call(
    bus: &Bus,
    caller: &Caller,
    tool: &str,
    args: JsonObject,
) -> Result<CallToolResult, ToolFailure> {
    let Some(inbox) = bus.inbox() else {
        return Err(ToolFailure::new("service_unavailable", "收件箱没开"));
    };
    let value = Value::Object(args);
    match tool {
        "inbox_ask" => ask(bus, &inbox, caller, value).await,
        "inbox_present" => present(bus, &inbox, caller, value).await,
        "inbox_recap" => recap(bus, &inbox, caller, value),
        "inbox_confirm" => confirm(bus, &inbox, caller, value),
        "inbox_notify" => notify(bus, &inbox, caller, value),
        "inbox_wait" => wait(&inbox, caller, &value).await,
        "inbox_cancel" => cancel(&inbox, caller, value),
        "inbox_update" => update(&inbox, caller, value),
        other => Err(ToolFailure::new(
            "invalid_input",
            format!("没有工具 {other}"),
        )),
    }
}
