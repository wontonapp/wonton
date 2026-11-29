//! 列表：合并自己的条目与确认卡片，`after` 用于长轮询。

use std::sync::Arc;
use std::time::Duration;

use axum::Extension;
use axum::Json;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use hyper::HeaderMap;
use serde::Deserialize;
use wonton_protocol::inbox::INBOX_WAIT_SECS;
use wonton_protocol::{InboxStatus, InboxType};

use super::super::{Gateway, TunnelPeer};
use super::access::{inbox, person};
use super::cards;

#[derive(Deserialize)]
pub(super) struct ListQuery {
    #[serde(default)]
    after: Option<u64>,
}

pub(super) async fn list(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    let inbox = match inbox(&gateway) {
        Ok(inbox) => inbox,
        Err(response) => return response,
    };
    let person = match person(&gateway, peer, &headers) {
        Ok(person) => person,
        Err(response) => return response,
    };
    let viewer = person.username.clone();
    let keeper = if person.is_owner() {
        gateway.owner.username().to_owned()
    } else {
        viewer.clone()
    };
    let now = crate::inbox::now_ms();
    let mut revision = inbox.revision();
    if let Some(after) = query.after {
        let mut cards = gateway
            .mcp
            .as_ref()
            .map(|e| e.bus.confirmations().subscribe());
        let mut own = inbox.subscribe();
        if after >= revision {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(INBOX_WAIT_SECS);
            loop {
                let changed = tokio::select! {
                    _ = own.changed() => true,
                    _ = async {
                        match cards.as_mut() {
                            Some(cards) => { let _ = cards.changed().await; }
                            None => std::future::pending::<()>().await,
                        }
                    } => true,
                    _ = tokio::time::sleep_until(deadline) => false,
                };
                revision = inbox.revision();
                if !changed || revision > after {
                    break;
                }
            }
        }
    }
    let mut list = inbox.list(&viewer, now);
    if let Some(endpoint) = &gateway.mcp {
        let confirmations = endpoint.bus.confirmations();
        let recipient = (!person.is_owner()).then_some(viewer.as_str());
        let (pending, finished, _) = confirmations.list(recipient);
        for card in pending.into_iter().chain(finished) {
            if !cards::card_allowed_for(&gateway, &card, &viewer) {
                continue;
            }
            let item = cards::confirm_item(&gateway, card, &keeper, now);
            let summary = crate::inbox::summarize_item(&item, &viewer);
            if item.status == InboxStatus::Pending
                && (item.kind == InboxType::Choice || item.kind == InboxType::Confirm)
            {
                list.counts.needing = list.counts.needing.saturating_add(1);
            }
            list.items.push(summary);
        }
    }
    crate::inbox::sort_list(&mut list.items);
    list.revision = revision.saturating_add(
        gateway
            .mcp
            .as_ref()
            .map(|e| e.bus.confirmations().revision())
            .unwrap_or_default(),
    );
    Json(list).into_response()
}
