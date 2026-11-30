//! 文件信息、删除，以及访问范围（房间授权、撤销）和发到“Wonton”私聊。

use axum::body::Bytes;
use axum::extract::{Extension, Path};
use axum::response::{IntoResponse, Response};
use hyper::StatusCode;
use hyper::header::HeaderMap;
use serde_json::json;
use wonton_protocol::{FileFailure, FileGrantRequest};

use super::super::api::languages;
use super::guard::{Caller, outcome_of, parse_id};
use super::response::respond;
use crate::files::{Failure, FileEvent, device_label};
use crate::l10n;

pub(super) async fn info(
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let langs = languages(&headers);
    let info = async {
        let id = parse_id(&id, &langs)?;
        caller.files.info(&id, &caller.who, &langs).await
    };
    respond(info.await.map(|info| axum::Json(info).into_response()))
}

pub(super) async fn delete(
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let langs = languages(&headers);
    let result = match parse_id(&id, &langs) {
        Ok(parsed) => {
            let device = device_label(&caller.device);
            caller
                .files
                .delete_for(caller.who.clone(), &parsed, device, &langs)
                .await
        }
        Err(e) => {
            let failed = Err(e);
            caller.audit("file_delete", &id, &failed);
            failed
        }
    };
    respond(result.map(|()| StatusCode::NO_CONTENT.into_response()))
}

pub(super) async fn grant(
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let langs = languages(&headers);
    let bots = async {
        let parsed = parse_id(&id, &langs)?;
        let request: FileGrantRequest = serde_json::from_slice(&body).map_err(|e| {
            Failure::new(
                FileFailure::InvalidInput,
                l10n::text(
                    &langs,
                    "files-invalid-room-body",
                    &[("error", e.to_string().into())],
                ),
            )
        })?;
        caller
            .files
            .grant_room_for(caller.who.clone(), &parsed, &request.room, &langs)
            .await
    }
    .await;
    caller.files.audit(&FileEvent {
        event: "file_grant",
        device: device_label(&caller.device),
        file: &id,
        range: None,
        bots: bots.as_ref().ok().map(Vec::as_slice),
        outcome: outcome_of(&bots),
    });
    respond(bots.map(|bots| axum::Json(json!({"bots": bots})).into_response()))
}

pub(super) async fn revoke(
    Extension(caller): Extension<Caller>,
    Path((id, bot)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let langs = languages(&headers);
    let revoked = async {
        let parsed = parse_id(&id, &langs)?;
        caller
            .files
            .revoke_bot_for(caller.who.clone(), &parsed, &bot, &langs)
            .await
    }
    .await;
    let bots = [bot];
    caller.files.audit(&FileEvent {
        event: "file_revoke",
        device: device_label(&caller.device),
        file: &id,
        range: None,
        bots: Some(&bots),
        outcome: outcome_of(&revoked),
    });
    respond(revoked.map(|()| StatusCode::NO_CONTENT.into_response()))
}

pub(super) async fn send_to_devices(
    Extension(caller): Extension<Caller>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let langs = languages(&headers);
    let sent = async {
        let parsed = parse_id(&id, &langs)?;
        caller
            .files
            .send_to_devices_for(caller.who.clone(), &parsed, &langs)
            .await
    }
    .await;
    caller.audit("file_send_to_devices", &id, &sent);
    respond(sent.map(|()| StatusCode::NO_CONTENT.into_response()))
}
