//! 工具共用的解析、发送方/收件人和回包。

use std::time::Duration;

use rmcp::model::{CallToolResult, ContentBlock};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::oneshot;
use wonton_protocol::{
    InboxAnswer, InboxAudience, InboxCreateReply as Reply, InboxItem, InboxLevel, InboxQuestion,
    InboxRecipient, InboxSender, InboxSenderKind, InboxStatus,
};

use super::super::store::{Inbox, InboxError};
use crate::mcp::audience::Subject;
use crate::mcp::{Bus, Caller, ToolFailure};
use crate::plugin::manifest::Permission;

pub(super) fn parse<T: DeserializeOwned>(value: Value) -> Result<T, ToolFailure> {
    serde_json::from_value(value)
        .map_err(|e| ToolFailure::new("invalid_input", format!("参数不对：{e}")))
}

pub(super) fn failure(error: InboxError) -> ToolFailure {
    ToolFailure::new(error.kind(), error.to_string())
}

pub(super) fn sender(caller: &Caller) -> InboxSender {
    InboxSender {
        kind: if caller.bot.is_some() {
            InboxSenderKind::Agent
        } else {
            InboxSenderKind::Plugin
        },
        id: caller.id.to_string(),
        display_name: caller.name.clone(),
        avatar: None,
    }
}

pub(super) fn recipient(
    bus: &Bus,
    caller: &Caller,
    audience: InboxAudience,
) -> Result<InboxRecipient, ToolFailure> {
    if audience == InboxAudience::Admins {
        let core = caller.id.as_str() == "app.wonton.core";
        if !core
            && !bus
                .plugins()
                .has_permission(&caller.id, &Permission::Notify)
        {
            return Err(ToolFailure::new(
                "permission_denied",
                "发所有管理员要 notify 权限",
            ));
        }
        return Ok(InboxRecipient::Admins);
    }
    let username = bus.recipient(caller, Subject::Tool).unwrap_or_else(|| {
        // 确认表的约定：None 是主人；共享 Bot 和没有 Bot 的插件也落到主人。
        bus.plugins().owner_name().to_owned()
    });
    Ok(InboxRecipient::Person { username })
}

pub(super) async fn finish(
    inbox: &std::sync::Arc<Inbox>,
    created: super::super::store::CreateReply,
    blocking: bool,
) -> Result<CallToolResult, ToolFailure> {
    let item = created.item;
    let mut reply = Reply {
        item_id: item.id.clone(),
        status: item.status,
        warning: created.warning,
        answer: None,
    };
    if blocking && let Some(receiver) = created.waiter {
        let expires = item
            .expires_at_ms
            .unwrap_or_else(|| item.created_at_ms.saturating_add(600_000));
        let now = inbox.clock_now();
        let wait_ms = expires.saturating_sub(now).max(1);
        match tokio::time::timeout(Duration::from_millis(wait_ms), receiver).await {
            Ok(Ok(answer)) => {
                if let Some(status) = inbox.status(&item.id) {
                    reply.status = status;
                }
                reply.answer = Some(answer);
            }
            Ok(Err(_)) => reply.status = InboxStatus::Expired,
            Err(_) => reply.status = InboxStatus::Expired,
        }
    }
    Ok(success_json(&reply))
}

pub(super) fn created_reply(created: super::super::store::CreateReply) -> CallToolResult {
    success_json(&Reply {
        item_id: created.item.id,
        status: created.item.status,
        warning: created.warning,
        answer: None,
    })
}

pub(super) fn ok_item(item: InboxItem) -> CallToolResult {
    success_json(&item)
}

pub(super) fn success_json<T: serde::Serialize>(value: &T) -> CallToolResult {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned());
    CallToolResult::success(vec![ContentBlock::text(text)])
}

/// `inbox_wait` 等答案时 `after_revision` 只是上次看到的版本；这里给测试和调用方保留一个未用的入口。
#[allow(dead_code)]
fn status_of(item: &InboxItem) -> InboxStatus {
    item.status
}

#[allow(dead_code)]
fn unused(_: InboxItem, _: InboxAnswer, _: InboxLevel, _: InboxQuestion, _: oneshot::Sender<()>) {}
