//! worker 事件：创建条目、取最近回答、回写投递结果。

use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use hyper::{HeaderMap, StatusCode};
use wonton_protocol::inbox::{
    InboxWorkerAnswer, InboxWorkerEvent, InboxWorkerEventKind, InboxWorkerResolve,
};
use wonton_protocol::{
    ConfirmAction, ConfirmPayload, InboxItem, InboxLevel, InboxPayload, InboxRecipient, InboxRisk,
    InboxSender, InboxSenderKind, InboxSource, InboxType, NoticePayload, RecapPayload,
};

use super::super::api::error_response;
use super::super::{Gateway, Person, TunnelPeer};
use super::access::{inbox, person};
use super::error::fail;
use crate::inbox::{CreateInput, Inbox, InboxError};

pub(super) async fn worker_event(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    let event: InboxWorkerEvent = match serde_json::from_slice(&body) {
        Ok(event) => event,
        Err(error) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "invalid_input",
                &format!("worker 事件不对：{error}"),
            );
        }
    };
    if event.worker_id.trim().is_empty() {
        return error_response(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "worker_id 不能为空",
        );
    }
    let delivery = match worker_create(&gateway, &inbox, &person, &event).await {
        Ok(item) => item,
        Err(error) => return fail(error),
    };
    Json(delivery).into_response()
}

#[allow(clippy::too_many_lines)]
async fn worker_create(
    gateway: &Gateway,
    inbox: &Arc<Inbox>,
    person: &Person,
    event: &InboxWorkerEvent,
) -> Result<InboxItem, InboxError> {
    let (kind, title, body, payload) = match event.event {
        InboxWorkerEventKind::Needs | InboxWorkerEventKind::Stuck => (
            InboxType::Confirm,
            event.title.clone().unwrap_or_else(|| {
                format!(
                    "{} 等你批准",
                    event
                        .name
                        .clone()
                        .unwrap_or_else(|| event.worker_id.clone())
                )
            }),
            event.body.clone().unwrap_or_default(),
            InboxPayload::Confirm(ConfirmPayload {
                title: event.title.clone().unwrap_or_else(|| "需要你拍板".into()),
                body: event.body.clone().unwrap_or_default(),
                detail: None,
                risk: event.risk.unwrap_or(InboxRisk::High),
                choices: vec![
                    wonton_protocol::ConfirmChoice {
                        action: ConfirmAction::Approve,
                        label: "允许".into(),
                    },
                    wonton_protocol::ConfirmChoice {
                        action: ConfirmAction::Deny,
                        label: "拒绝".into(),
                    },
                ],
            }),
        ),
        InboxWorkerEventKind::Done if event.choices.is_empty() => (
            InboxType::Notice,
            event.title.clone().unwrap_or_else(|| "做完了".into()),
            event.body.clone().unwrap_or_default(),
            InboxPayload::Notice(NoticePayload {
                title: event.title.clone().unwrap_or_else(|| "做完了".into()),
                body: event.body.clone().unwrap_or_default(),
                level: InboxLevel::Info,
                link: None,
                action: None,
            }),
        ),
        InboxWorkerEventKind::Done => (
            InboxType::Recap,
            event.title.clone().unwrap_or_else(|| "做完了".into()),
            event.body.clone().unwrap_or_default(),
            InboxPayload::Recap(RecapPayload {
                summary: event.body.clone().unwrap_or_else(|| "worker 做完了".into()),
                question: None,
                actions: event.choices.iter().take(2).cloned().collect::<Vec<_>>(),
            }),
        ),
        InboxWorkerEventKind::Other => (
            InboxType::Notice,
            event.title.clone().unwrap_or_else(|| "worker 更新".into()),
            event.body.clone().unwrap_or_default(),
            InboxPayload::Notice(NoticePayload {
                title: event.title.clone().unwrap_or_else(|| "worker 更新".into()),
                body: event.body.clone().unwrap_or_default(),
                level: InboxLevel::Info,
                link: None,
                action: None,
            }),
        ),
    };
    let source = InboxSource {
        room_id: None,
        thread_id: None,
        worker_id: Some(event.worker_id.clone()),
        task: event.task.clone(),
    };
    let created = inbox.create(CreateInput {
        kind,
        sender: InboxSender {
            kind: InboxSenderKind::Worker,
            id: event.worker_id.clone(),
            display_name: event
                .name
                .clone()
                .unwrap_or_else(|| event.worker_id.clone()),
            avatar: None,
        },
        recipient: InboxRecipient::Person {
            username: person.username.clone(),
        },
        title,
        body,
        level: None,
        source: Some(source),
        blocking: matches!(
            event.event,
            InboxWorkerEventKind::Needs | InboxWorkerEventKind::Stuck
        ),
        dedupe_key: Some(format!("worker:{}:{:?}", event.worker_id, event.event)),
        payload,
        expires_in_ms: event
            .expires_at_ms
            .map(|at| at.saturating_sub(crate::inbox::now_ms())),
        page: None,
    })?;
    let _ = gateway;
    Ok(created.item)
}

pub(super) async fn worker_answer(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(worker_id): Path<String>,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let _person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    match inbox.latest_for_worker(&worker_id) {
        Some((item, delivery)) => Json(InboxWorkerAnswer {
            worker_id,
            item_id: item.id,
            status: item.status,
            answer: item.answer,
            confirm_action: None,
            delivery,
        })
        .into_response(),
        None => error_response(StatusCode::NOT_FOUND, "not_found", "没有这个 worker 的条目"),
    }
}

pub(super) async fn worker_resolve(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(worker_id): Path<String>,
    body: Bytes,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let _person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    let resolve: InboxWorkerResolve = match serde_json::from_slice(&body) {
        Ok(resolve) => resolve,
        Err(error) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "invalid_input",
                &format!("投递结果不对：{error}"),
            );
        }
    };
    match inbox.resolve_worker(&worker_id, resolve.delivery, resolve.error) {
        Ok(item) => Json(item).into_response(),
        Err(error) => fail(error),
    }
}
