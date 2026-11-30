use axum::response::Response;
use hyper::StatusCode;
use serde::Deserialize;
use wonton_protocol::TabRef;

use super::{Gateway, failed};
use crate::gateway::api::error_response;
use crate::plugin::PluginId;
use crate::plugin::pins::PanelPin;

#[allow(clippy::result_large_err)]
pub(crate) fn find_pin(
    gateway: &Gateway,
    pin: &str,
) -> Result<Option<(PluginId, String, PanelPin)>, Response> {
    gateway
        .plugins
        .store()
        .pins()
        .find(pin)
        .map_err(|e| failed(gateway, StatusCode::INTERNAL_SERVER_ERROR, e))
}

#[derive(Deserialize)]
pub(crate) struct PinRef {
    pub(crate) pin: String,
}

#[allow(clippy::result_large_err)]
pub(crate) fn resource_pin(
    gateway: &Gateway,
    pin: &str,
) -> Result<(PluginId, PluginId, String, PanelPin, String), Response> {
    let Some((owner, bot, found)) = find_pin(gateway, pin)? else {
        return Err(error_response(
            StatusCode::NOT_FOUND,
            "not_found",
            "没有这个钉页",
        ));
    };
    let wonton_protocol::TabRef::UiResource { resource_uri, .. } = &found.tab else {
        return Err(error_response(
            StatusCode::NOT_FOUND,
            "not_found",
            "这一页不是 MCP Apps 界面",
        ));
    };
    let TabRef::UiResource { plugin_id, .. } = &found.tab else {
        unreachable!("already matched");
    };
    let provider = PluginId::parse(plugin_id)
        .map_err(|_| error_response(StatusCode::NOT_FOUND, "not_found", "界面的插件 ID 不对"))?;
    let resource_uri = resource_uri.to_owned();
    Ok((owner, provider, bot, found, resource_uri))
}
