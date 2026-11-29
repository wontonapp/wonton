use std::sync::Arc;

use rmcp::model::{CallToolResult, JsonObject};
use serde_json::Value;

use super::super::audit::{Decision, Record};
use super::super::{Bus, Caller, ToolFailure, core_tools, naming};
use super::definitions::{LIST, PIN, UNPIN};
use super::execute::{list, pin, unpin};
use crate::bot_activity::Guard;

pub async fn call(
    bus: &Arc<Bus>,
    caller: &Caller,
    tool: &str,
    args: JsonObject,
    activity: Guard,
) -> CallToolResult {
    let name = naming::join(naming::CORE, tool);
    let value = Value::Object(args.clone());
    let outcome = match tool {
        PIN => pin(bus, caller, &args, activity).await,
        UNPIN => unpin(bus, caller, &args),
        LIST => list(bus, caller),
        _ => Err(ToolFailure::new(
            "invalid_input",
            format!("没有工具 {name}"),
        )),
    };
    match outcome {
        Ok(result) => {
            bus.audit.record(&Record {
                caller: caller.id.as_str(),
                tool: &name,
                arguments: &value,
                decision: Decision::Allowed,
                basis: None,
                outcome: Some("ok"),
                files: &[],
            });
            core_tools::success(&result)
        }
        Err(failure) => bus.deny(caller, &name, &value, &failure),
    }
}
