//! `inbox_recap`、`inbox_confirm`、`inbox_notify`：一次建卡就返回的条目。

use rmcp::model::CallToolResult;
use serde_json::Value;
use wonton_protocol::inbox_request::{InboxConfirmRequest, InboxNoticeRequest, InboxRecapRequest};
use wonton_protocol::{ConfirmPayload, InboxPayload, NoticePayload, RecapPayload};

use super::super::store::{CreateInput, Inbox};
use super::common::{created_reply, failure, parse, recipient, sender};
use crate::mcp::{Bus, Caller, ToolFailure};

pub(super) fn recap(
    bus: &Bus,
    inbox: &std::sync::Arc<Inbox>,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxRecapRequest = parse(value)?;
    let payload = RecapPayload {
        summary: request.summary.clone(),
        question: request.question.clone(),
        actions: request.actions,
    };
    let created = inbox
        .create(CreateInput {
            kind: wonton_protocol::InboxType::Recap,
            sender: sender(caller),
            recipient: recipient(bus, caller, request.audience)?,
            title: request.summary.chars().take(120).collect(),
            body: request.summary,
            level: None,
            source: None,
            blocking: request.blocking,
            dedupe_key: request.dedupe_key,
            payload: InboxPayload::Recap(payload),
            expires_in_ms: request.expires_in_ms,
            page: None,
        })
        .map_err(failure)?;
    // 同步建条目；阻塞时由 HTTP 客户端随后用 wait 轮询，不在这里挂住命令。
    Ok(created_reply(created))
}

pub(super) fn confirm(
    bus: &Bus,
    inbox: &std::sync::Arc<Inbox>,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxConfirmRequest = parse(value)?;
    let payload = ConfirmPayload {
        title: request.title.clone(),
        body: request.body.clone(),
        detail: request.detail,
        risk: request.risk,
        choices: request.choices,
    };
    let created = inbox
        .create(CreateInput {
            kind: wonton_protocol::InboxType::Confirm,
            sender: sender(caller),
            recipient: recipient(bus, caller, request.audience)?,
            title: request.title,
            body: request.body,
            level: None,
            source: None,
            blocking: request.blocking,
            dedupe_key: request.dedupe_key,
            payload: InboxPayload::Confirm(payload),
            expires_in_ms: request.expires_in_ms,
            page: None,
        })
        .map_err(failure)?;
    Ok(created_reply(created))
}

pub(super) fn notify(
    bus: &Bus,
    inbox: &std::sync::Arc<Inbox>,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxNoticeRequest = parse(value)?;
    let payload = NoticePayload {
        title: request.title.clone(),
        body: request.body.clone(),
        level: request.level,
        link: request.link,
        action: request.action,
    };
    let created = inbox
        .create(CreateInput {
            kind: wonton_protocol::InboxType::Notice,
            sender: sender(caller),
            recipient: recipient(bus, caller, request.audience)?,
            title: request.title,
            body: request.body,
            level: Some(request.level),
            source: None,
            blocking: false,
            dedupe_key: request.dedupe_key,
            payload: InboxPayload::Notice(payload),
            expires_in_ms: None,
            page: None,
        })
        .map_err(failure)?;
    Ok(created_reply(created))
}
