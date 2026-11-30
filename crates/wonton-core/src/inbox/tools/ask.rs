//! `inbox_ask`：问题卡。

use rmcp::model::CallToolResult;
use serde_json::Value;
use wonton_protocol::inbox_request::InboxAskRequest;
use wonton_protocol::inbox_validate::validate_choice;
use wonton_protocol::{ChoicePayload, InboxPayload};

use super::super::store::{CreateInput, Inbox};
use super::common::{failure, finish, parse, recipient, sender};
use crate::mcp::{Bus, Caller, ToolFailure};

fn payload_choice(request: &InboxAskRequest) -> Result<ChoicePayload, ToolFailure> {
    let payload = ChoicePayload {
        questions: request.questions.clone(),
    };
    validate_choice(&payload).map_err(|e| ToolFailure::new("invalid_input", e.to_string()))?;
    Ok(payload)
}

pub(super) async fn ask(
    bus: &Bus,
    inbox: &std::sync::Arc<Inbox>,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    if bus.inbox().is_none() {
        return Err(ToolFailure::new("service_unavailable", "收件箱没开"));
    }
    let request: InboxAskRequest = parse(value)?;
    let payload = payload_choice(&request)?;
    let created = inbox
        .create(CreateInput {
            kind: wonton_protocol::InboxType::Choice,
            sender: sender(caller),
            recipient: recipient(bus, caller, request.audience)?,
            title: request.title.unwrap_or_default(),
            body: String::new(),
            level: None,
            source: None,
            blocking: request.blocking,
            dedupe_key: request.dedupe_key,
            payload: InboxPayload::Choice(payload),
            expires_in_ms: request.expires_in_ms,
            page: None,
        })
        .map_err(failure)?;
    finish(inbox, created, request.blocking).await
}
