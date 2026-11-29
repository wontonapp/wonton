//! 条目详情：确认卡片按卡片投影，普通条目带页面令牌。

use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use hyper::HeaderMap;
use wonton_protocol::InboxStatus;
use wonton_protocol::inbox::{InboxPageView, InboxView};

use super::super::{Gateway, TunnelPeer};
use super::access::{inbox, person};
use super::cards;
use super::error::fail;
use crate::inbox::InboxError;

pub(super) async fn detail(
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
    let viewer = person.username.clone();
    let keeper = if person.is_owner() {
        gateway.owner.username().to_owned()
    } else {
        viewer.clone()
    };
    if let Some(card_id) = crate::inbox::confirmation_id(&id) {
        let Some(endpoint) = &gateway.mcp else {
            return fail(InboxError::ServiceUnavailable);
        };
        if let Some(card) = endpoint.bus.confirmations().card(card_id) {
            if !cards::card_allowed_for(&gateway, &card, &viewer) {
                return fail(InboxError::NotYours);
            }
            let item = cards::confirm_item(&gateway, card, &keeper, now);
            let pending = matches!(item.status, InboxStatus::Pending);
            let view = InboxView {
                item,
                page: None,
                can_answer: pending,
                can_reedit: false,
                read_by_me: Some(viewer),
            };
            return Json(view).into_response();
        }
    }
    match inbox.view(&viewer, &id, now) {
        Ok(mut view) => {
            if let Some(page) = view.page.take() {
                let token = inbox.page_tokens().issue(&id, now);
                view.page = Some(InboxPageView {
                    url: wonton_protocol::inbox_page_path(&id, &token),
                    network_domains: page.network_domains,
                    csp: page.csp,
                });
            }
            Json(view).into_response()
        }
        Err(error) => fail(error),
    }
}
