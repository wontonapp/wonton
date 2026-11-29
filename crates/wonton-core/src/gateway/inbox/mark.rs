//! 标记类操作：确认、已读、取消、稍后。

use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use hyper::{HeaderMap, StatusCode};
use serde::Deserialize;
use wonton_protocol::InboxAnswerAction;
use wonton_protocol::inbox::InboxAnswerInput;

use super::super::api::error_response;
use super::super::{Gateway, TunnelPeer};
use super::access::{inbox, person};
use super::answer;
use super::error::fail;

pub(super) async fn acknowledge(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    let now = crate::inbox::now_ms();
    let input = InboxAnswerInput {
        answer_id: format!("ack-{id}-{now}"),
        action: InboxAnswerAction::Acknowledge,
        answers: Vec::new(),
        action_id: None,
        comment: None,
    };
    if crate::inbox::confirmation_id(&id).is_some() {
        return answer::answer(
            State(gateway),
            peer,
            headers,
            Path(id),
            Bytes::from(serde_json::to_vec(&input).unwrap_or_default()),
        )
        .await;
    }
    match inbox.answer(&person.username, &id, input) {
        Ok(_) => match inbox.view(&person.username, &id, now) {
            Ok(view) => Json(view).into_response(),
            Err(error) => fail(error),
        },
        Err(error) => fail(error),
    }
}

pub(super) async fn read(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    match inbox.read(&person.username, &id) {
        Ok(item) => Json(item).into_response(),
        Err(error) => fail(error),
    }
}

pub(super) async fn cancel(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    match inbox.cancel_by_viewer(&person.username, &id, None) {
        Ok(item) => Json(item).into_response(),
        Err(error) => fail(error),
    }
}

#[derive(Deserialize)]
pub(super) struct SnoozeBody {
    preset: wonton_protocol::InboxSnoozePreset,
    #[serde(default)]
    timezone_offset_min: Option<i32>,
}

pub(super) async fn snooze(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(id): Path<String>,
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
    let body: SnoozeBody = match serde_json::from_slice(&body) {
        Ok(body) => body,
        Err(error) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "invalid_input",
                &format!("稍后参数不对：{error}"),
            );
        }
    };
    match inbox.snooze(&person.username, &id, body.preset, body.timezone_offset_min) {
        Ok(item) => Json(item).into_response(),
        Err(error) => fail(error),
    }
}
