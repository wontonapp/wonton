//! `inbox_wait`、`inbox_cancel`、`inbox_update`：等答案、撤回和更新已有条目。

use rmcp::model::CallToolResult;
use serde_json::{Value, json};
use wonton_protocol::inbox_request::{InboxCancelRequest, InboxUpdateRequest, InboxWaitRequest};

use super::super::store::Inbox;
use super::common::{failure, ok_item, parse, success_json};
use crate::mcp::{Caller, ToolFailure};

pub(super) async fn wait(
    inbox: &Inbox,
    caller: &Caller,
    value: &Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxWaitRequest = parse(value.clone())?;
    let item = inbox
        .wait_for_sender(caller.id.as_str(), &request.item_id, request.after_revision)
        .await
        .map_err(failure)?;
    Ok(success_json(&json!({
        "item_id": item.id,
        "status": item.status,
        "answer": item.answer,
    })))
}

pub(super) fn cancel(
    inbox: &Inbox,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxCancelRequest = parse(value)?;
    let item = inbox
        .cancel_by_sender(caller.id.as_str(), &request.item_id, request.reason)
        .map_err(failure)?;
    Ok(ok_item(item))
}

pub(super) fn update(
    inbox: &Inbox,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxUpdateRequest = parse(value)?;
    let item = inbox
        .update_by_sender(
            caller.id.as_str(),
            &request.item_id,
            request.summary,
            request.progress,
        )
        .map_err(failure)?;
    Ok(ok_item(item))
}
