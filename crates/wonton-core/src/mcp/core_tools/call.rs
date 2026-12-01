use std::sync::Arc;

use rmcp::model::{CallToolResult, ContentBlock, JsonObject};
use serde_json::Value;

use super::super::audit::{Decision, Record};
use super::super::{
    Bus, Caller, ToolFailure, agent_install, authoring_tools, file_tools, naming, panel_tools,
    people_tools, profile_tools, save_tools, send_message_tool,
};
use super::catalog::search;
use super::definitions::{HELP, INSTALL, LIST, SEARCH, SEND_MESSAGE, SET_PERMISSION, UNINSTALL};
use super::help::help;
use super::list::list;
use super::permission::set_permission;
use super::uninstall::uninstall;
use crate::bot_activity::Guard;
use wonton_protocol::{
    INBOX_ASK_TOOL, INBOX_CANCEL_TOOL, INBOX_CONFIRM_TOOL, INBOX_NOTICE_TOOL, INBOX_PRESENT_TOOL,
    INBOX_RECAP_TOOL, INBOX_UPDATE_TOOL, INBOX_WAIT_TOOL,
};

pub async fn call(
    bus: &Arc<Bus>,
    caller: &Caller,
    tool: &str,
    args: JsonObject,
    activity: Guard,
) -> CallToolResult {
    let name = naming::join(naming::CORE, tool);
    // 总线拆完只交裸名；直接拿完整名调的也认。
    let bare = tool.strip_prefix("wonton__").unwrap_or(tool);
    let value = Value::Object(args.clone());
    let read = match tool {
        LIST => Ok(list(bus)),
        SEARCH => search(bus, &args).await,
        INSTALL => return agent_install::install(bus, caller, &name, args, activity).await,
        UNINSTALL => return uninstall(bus, caller, &name, args, activity).await,
        SET_PERMISSION => return set_permission(bus, caller, &name, args, activity).await,
        HELP => help(bus, &args).await,
        authoring_tools::GUIDE => Ok(authoring_tools::guide()),
        authoring_tools::CHECK => authoring_tools::check(bus, caller, &args).await,
        authoring_tools::STATUS => authoring_tools::status(bus, caller, &args).await,
        file_tools::VIEW | file_tools::SHARE => {
            return file_tools::call(bus, caller, tool, args).await;
        }
        save_tools::LIST => save_tools::list(bus).await,
        save_tools::SAVE => return save_tools::save(bus, caller, args, activity).await,
        profile_tools::GET | profile_tools::SET => {
            return profile_tools::call(bus, caller, tool, args).await;
        }
        people_tools::USER_LOCALE => people_tools::call(bus, caller, &args),
        SEND_MESSAGE => {
            return send_message_tool::call(bus, caller, &name, args, activity).await;
        }
        panel_tools::PIN | panel_tools::UNPIN | panel_tools::LIST => {
            return panel_tools::call(bus, caller, bare, args, activity).await;
        }
        _ if matches!(
            naming::join(naming::CORE, bare).as_str(),
            INBOX_ASK_TOOL
                | INBOX_PRESENT_TOOL
                | INBOX_RECAP_TOOL
                | INBOX_CONFIRM_TOOL
                | INBOX_NOTICE_TOOL
                | INBOX_WAIT_TOOL
                | INBOX_CANCEL_TOOL
                | INBOX_UPDATE_TOOL
        ) =>
        {
            return match crate::inbox::call(bus, caller, bare, args).await {
                Ok(result) => result,
                Err(failure) => bus.deny(caller, &name, &value, &failure),
            };
        }
        _ => Err(ToolFailure::new(
            "invalid_input",
            format!("没有工具 {name}"),
        )),
    };
    match read {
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
            success(&result)
        }
        Err(failure) => bus.deny(caller, &name, &value, &failure),
    }
}

pub(in crate::mcp) fn success(value: &Value) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(value.to_string())])
}
