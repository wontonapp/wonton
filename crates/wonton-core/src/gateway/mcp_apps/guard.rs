use axum::Extension;
use axum::response::Response;
use hyper::{HeaderMap, StatusCode};

use super::{Gateway, TunnelPeer};
use crate::gateway::api::{error_response, has_owner_token};
use crate::gateway::isolation;
use crate::l10n;

pub(crate) fn unauthorized(
    gateway: &Gateway,
    peer: Option<Extension<TunnelPeer>>,
    headers: &HeaderMap,
) -> Option<Response> {
    if gateway
        .device_user(peer.map(|Extension(peer)| peer))
        .is_none()
        && !has_owner_token(gateway, headers)
    {
        return Some(error_response(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "这台设备没有配对或者已被移除，要重新配对",
        ));
    }
    if !isolation::not_from_another_page(headers, &gateway.core_origin()) {
        return Some(error_response(
            StatusCode::FORBIDDEN,
            "cross_site",
            "界面接口不接受其他网页发来的请求",
        ));
    }
    None
}

pub(crate) fn failed(
    gateway: &Gateway,
    status: StatusCode,
    error: impl std::fmt::Display,
) -> Response {
    let langs = gateway.plugins.owner_languages();
    error_response(
        status,
        "source_unavailable",
        &l10n::text(
            &langs,
            "mcp-app-failed",
            &[("error", error.to_string().into())],
        ),
    )
}
