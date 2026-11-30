use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use hyper::{HeaderMap, StatusCode};
use serde::Deserialize;
use serde_json::json;
use wonton_protocol::PanelScope;

use super::{Gateway, TunnelPeer, failed, find_pin, unauthorized};
use crate::gateway::api::error_response;

#[derive(Deserialize)]
pub(crate) struct MessageRequest {
    pin: String,
    text: String,
}

pub(crate) async fn message(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Json(body): Json<MessageRequest>,
) -> Response {
    if let Some(response) = unauthorized(&gateway, peer, &headers) {
        return response;
    }
    let Some(matrix) = &gateway.matrix else {
        return failed(
            &gateway,
            StatusCode::SERVICE_UNAVAILABLE,
            "核心没有接上 Matrix",
        );
    };
    let Some((plugin, bot, found)) = (match find_pin(&gateway, &body.pin) {
        Ok(found) => found,
        Err(response) => return response,
    }) else {
        return error_response(StatusCode::NOT_FOUND, "not_found", "没有这个钉页");
    };
    let room = match &found.scope {
        PanelScope::Room { room_id } => room_id.clone(),
        PanelScope::Main => {
            let entry = gateway
                .plugins
                .store()
                .bots()
                .entry(&plugin, &bot)
                .ok()
                .flatten();
            let Some(room) = entry.map(|entry| entry.account.home_room) else {
                return error_response(StatusCode::NOT_FOUND, "not_found", "找不到钉页的 Bot 房间");
            };
            room
        }
    };
    let text = body.text.trim();
    if text.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "invalid_input", "消息是空的");
    }
    let login = match gateway
        .app_calls
        .owner_login(matrix, gateway.owner.username())
        .await
    {
        Ok(login) => login,
        Err(e) => return failed(&gateway, StatusCode::BAD_GATEWAY, e),
    };
    let session = matrix.session(&login);
    let sent = session
        .send_message(&room, &json!({"msgtype": "m.text", "body": text}))
        .await;
    match sent {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        // 令牌被拒（设备被删了）：清掉缓存重登一次，再发。
        Err(crate::matrix::MatrixError::Rejected { status: 401, .. }) => {
            gateway.app_calls.drop_owner_session(&login).await;
            let login = match gateway
                .app_calls
                .owner_login(matrix, gateway.owner.username())
                .await
            {
                Ok(login) => login,
                Err(e) => return failed(&gateway, StatusCode::BAD_GATEWAY, e),
            };
            let session = matrix.session(&login);
            match session
                .send_message(&room, &json!({"msgtype": "m.text", "body": text}))
                .await
            {
                Ok(_) => StatusCode::NO_CONTENT.into_response(),
                Err(e) => failed(&gateway, StatusCode::BAD_GATEWAY, e),
            }
        }
        Err(e) => failed(&gateway, StatusCode::BAD_GATEWAY, e),
    }
}
