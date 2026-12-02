use std::sync::Arc;

use axum::Router;
use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;
use hyper::header::HOST;
use tower::ServiceExt;

use super::super::{
    Gateway, api, auth, capabilities, core_routes, files, health, lan, matrix, mcp, models, notify,
    pages, plugin_web, push, sharing,
};
use crate::config::HostKind;
use crate::l10n;

/// 网关的完整路由。服务时需要 `into_make_service_with_connect_info::<SocketAddr>()`。
pub fn router(gateway: Arc<Gateway>) -> Router {
    let core = core_routes::routes(gateway.clone());
    Router::new().fallback(move |req: Request| dispatch(gateway.clone(), core.clone(), req))
}

pub(crate) fn request_host(req: &Request) -> String {
    req.headers()
        .get(HOST)
        .and_then(|h| h.to_str().ok())
        .map(str::to_owned)
        .or_else(|| req.uri().authority().map(|a| a.to_string()))
        .unwrap_or_default()
}

async fn dispatch(gateway: Arc<Gateway>, core: Router, req: Request) -> Response {
    if req.extensions().get::<sharing::SharePeer>().is_some() {
        return sharing::dispatch(gateway, core, req).await;
    }
    let host = request_host(&req);
    match gateway.public.classify(&host) {
        HostKind::Core => match core.oneshot(req).await {
            Ok(response) => response,
            Err(never) => match never {},
        },
        HostKind::Auth => auth::request(&gateway, req).await,
        HostKind::Matrix => matrix::client_request(gateway, req).await,
        HostKind::PluginMatrix => matrix::bot_request(&gateway, req).await,
        HostKind::PluginModels => models::request(&gateway, req).await,
        HostKind::PluginCapability(capability) => {
            capabilities::request(&gateway, &capability, req).await
        }
        HostKind::Push => push::gateway_request(&gateway, req).await,
        HostKind::PluginMcp => mcp::request(&gateway, req).await,
        HostKind::PluginHealth => health::request(&gateway, req).await,
        HostKind::PluginNotify => notify::request(&gateway, req).await,
        HostKind::FileHooks => files::hook_request(&gateway, req).await,
        HostKind::Plugin(slug) => plugin_web::request(&gateway, &slug, req).await,
        HostKind::Lan(ip) => lan::request(&gateway, ip, &req),
        HostKind::Unknown => {
            let langs = api::languages(req.headers());
            pages::error(
                StatusCode::NOT_FOUND,
                "unknown_host",
                &l10n::text(
                    &langs,
                    "gateway-unknown-host",
                    &[("host", host.as_str().into())],
                ),
                &langs,
                pages::Format::of(req.headers()),
            )
        }
    }
}
