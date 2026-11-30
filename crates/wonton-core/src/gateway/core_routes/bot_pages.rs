use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post, put};

use super::super::Gateway;

/// Bot 活动和 MCP Apps 界面的宿主页、转发。
pub(super) fn bot_page_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            wonton_protocol::BOT_ACTIVITY_PATH,
            get(super::super::bot_activity::get),
        )
        .route(
            wonton_protocol::BOT_PANEL_PINS_PATH,
            get(super::super::panel_pins::list),
        )
        .route(
            &wonton_protocol::bot_panel_pin_path("{id}"),
            delete(super::super::panel_pins::remove),
        )
        .route(
            &wonton_protocol::bot_panel_pin_seen_path("{id}"),
            post(super::super::panel_pins::seen),
        )
        .route(
            &wonton_protocol::bot_panel_consent_path("{plugin_id}", "{bot}"),
            put(super::super::panel_pins::consent),
        )
        .route(
            &wonton_protocol::mcp_app_host_path("{pin}"),
            get(super::super::mcp_apps::host),
        )
        .route(
            wonton_protocol::MCP_APP_CALLS_PATH,
            post(super::super::mcp_apps::call),
        )
        .route(
            &wonton_protocol::mcp_app_call_path("{id}"),
            get(super::super::mcp_apps::result),
        )
        .route(
            wonton_protocol::MCP_APP_READ_PATH,
            post(super::super::mcp_apps::read),
        )
        .route(
            wonton_protocol::MCP_APP_TOOLS_PATH,
            post(super::super::mcp_apps::tools),
        )
        .route(
            wonton_protocol::MCP_APP_MESSAGE_PATH,
            post(super::super::mcp_apps::message),
        )
}
