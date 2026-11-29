//! 拿到收件箱服务与来访者。

use std::sync::Arc;

use axum::Extension;
use axum::response::Response;
use hyper::{HeaderMap, StatusCode};

use super::super::api::{error_response, plugin_denied, requester};
use super::super::{Gateway, Person, TunnelPeer};
use crate::inbox::Inbox;

#[allow(clippy::result_large_err)]
pub(super) fn inbox(gateway: &Gateway) -> Result<Arc<Inbox>, Response> {
    gateway
        .mcp
        .as_ref()
        .and_then(|endpoint| endpoint.bus.inbox())
        .ok_or_else(|| {
            error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable",
                "收件箱没开",
            )
        })
}

#[allow(clippy::result_large_err)]
pub(super) fn person(
    gateway: &Gateway,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
) -> Result<Person, Response> {
    if let Some(denied) = plugin_denied(gateway, peer, headers) {
        return Err(denied);
    }
    requester(gateway, peer, headers).map_err(|response| *response)
}
