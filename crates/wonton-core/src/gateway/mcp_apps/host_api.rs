use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use hyper::{HeaderMap, StatusCode};
use serde_json::json;

use super::{
    Gateway, TunnelPeer, error_page, failed, frame_policy, host_page, host_policy, html,
    resource_csp, resource_pin, unauthorized,
};

pub(crate) async fn host(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(pin): Path<String>,
) -> Response {
    if let Some(response) = unauthorized(&gateway, peer, &headers) {
        return response;
    }
    let (_, plugin, _, _, uri) = match resource_pin(&gateway, &pin) {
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
    let Some(server) = gateway
        .plugins
        .mcp_servers()
        .into_iter()
        .find(|server| server.id == plugin)
    else {
        return error_page(&gateway, "提供这个界面的插件没有在运行").into_response();
    };
    let result = match mcp.bus.upstreams().read_contents(&server, &uri).await {
        Ok(result) => result,
        Err(e) => return error_page(&gateway, &e.to_string()).into_response(),
    };
    let app = match html(&result.contents) {
        Ok(app) => app,
        Err(e) => return error_page(&gateway, &e).into_response(),
    };
    let csp = resource_csp(&result.contents);
    let payload = json!({
        "pin": pin,
        "html": app,
        "csp": frame_policy(csp),
        "origin": gateway.core_origin(),
    });
    let mut response = host_page(&gateway, payload).into_response();
    let policy = host_policy();
    if let Ok(value) = policy.parse() {
        response
            .headers_mut()
            .insert("content-security-policy", value);
    }
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
}
