use rmcp::model::JsonObject;
use serde_json::Value;

use super::super::{Bus, ToolFailure};

pub(super) async fn help(bus: &Bus, args: &JsonObject) -> Result<Value, ToolFailure> {
    let Some(help) = bus.help.get() else {
        return Err(ToolFailure::new(
            "service_unavailable",
            "帮助文档没有接上，过一会再试",
        ));
    };
    let text = |key: &str| args.get(key).and_then(Value::as_str);
    let answer = help.answer(text("topic"), text("lang")).await;
    answer.map_err(|e| ToolFailure::new(e.kind(), e.to_string()))
}
