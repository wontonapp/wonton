use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use hyper::{HeaderMap, StatusCode};
use serde_json::json;

use super::{Gateway, PinRef, TunnelPeer, failed, resource_pin, unauthorized};

pub(crate) async fn tools(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Json(body): Json<PinRef>,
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
    match mcp.bus.app_tools(&plugin).await {
        Ok(tools) => Json(json!({"tools": tools})).into_response(),
        Err(failure) => failed(&gateway, StatusCode::BAD_GATEWAY, failure.message),
    }
}
