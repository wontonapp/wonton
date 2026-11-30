use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use hyper::{HeaderMap, StatusCode};
use serde::Deserialize;

use super::{Gateway, TunnelPeer, failed, resource_pin, unauthorized};

#[derive(Deserialize)]
pub(crate) struct ReadRequest {
    pin: String,
    uri: String,
}

pub(crate) async fn read(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Json(body): Json<ReadRequest>,
) -> Response {
    if let Some(response) = unauthorized(&gateway, peer, &headers) {
        return response;
    }
    let (_, plugin, _, _, _) = match resource_pin(&gateway, &body.pin) {
        Ok(found) => found,
        Err(response) => return response,
    };
    let Some(mcp) = &gateway.mcp else {
        return failed(
            &gateway,
            StatusCode::SERVICE_UNAVAILABLE,
            "核心没有接上总线",
        );
    };
    match mcp.bus.app_read(&plugin, &body.uri).await {
        Ok(result) => Json(result).into_response(),
        Err(failure) => failed(&gateway, StatusCode::BAD_GATEWAY, failure.message),
    }
}
