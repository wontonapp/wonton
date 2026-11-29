//! 作答：确认卡片回到确认表，普通条目走收件箱作答。

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use hyper::{HeaderMap, StatusCode};
use wonton_protocol::inbox::{InboxAnswerInput, InboxView};

use super::super::api::{error_response, languages};
use super::super::{Gateway, TunnelPeer};
use super::access::{inbox, person};
use super::cards;
use super::error::fail;
use crate::inbox::InboxError;

pub(super) async fn answer(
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
    let input: InboxAnswerInput = match serde_json::from_slice(&body) {
        Ok(input) => input,
        Err(error) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "invalid_input",
                &format!("答案不是合法 JSON：{error}"),
            );
        }
    };
    let now = crate::inbox::now_ms();
    if let Some(card_id) = crate::inbox::confirmation_id(&id) {
        let Some(endpoint) = &gateway.mcp else {
            return fail(InboxError::ServiceUnavailable);
        };
        if let Some(card) = endpoint.bus.confirmations().card(card_id) {
            let Some((answer, choice_id)) = cards::confirm_answer_of(&card, &input) else {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_input",
                    "答案不是这张卡片的档",
                );
            };
            return match endpoint.bus.confirmations().answer_with_secrets_by(
                card_id,
                answer,
                choice_id.as_deref(),
                Default::default(),
                Default::default(),
                Vec::new(),
                &languages(&headers),
                Some(&person.username),
            ) {
                Ok(state) => {
                    let _ = state;
                    let item = cards::confirm_item(&gateway, card, &person.username, now);
                    Json(InboxView {
                        item,
                        page: None,
                        can_answer: false,
                        can_reedit: false,
                        read_by_me: Some(person.username),
                    })
                    .into_response()
                }
                Err(error) => {
                    use crate::mcp::AnswerError;
                    let status = match error {
                        AnswerError::NotFound => StatusCode::NOT_FOUND,
                        AnswerError::Expired | AnswerError::AlreadyAnswered => StatusCode::CONFLICT,
                        AnswerError::UnknownAnswer | AnswerError::Secrets(_) => {
                            StatusCode::BAD_REQUEST
                        }
                    };
                    error_response(status, error.kind(), &error.to_string())
                }
            };
        }
    }
    match inbox.answer(&person.username, &id, input) {
        Ok(_outcome) => match inbox.view(&person.username, &id, now) {
            Ok(view) => Json(view).into_response(),
            Err(error) => fail(error),
        },
        Err(error) => fail(error),
    }
}
