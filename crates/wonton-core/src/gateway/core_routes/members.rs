use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};

use super::super::{Gateway, family, plugin_audience};

/// 家人和共享 Bot（ADR-0045）：邀请、设置、配对码、移除、插件开放。
pub(super) fn member_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            wonton_protocol::MEMBER_SYNC_PATH,
            post(super::super::family_private::retry),
        )
        .route(
            wonton_protocol::FAMILY_ROOM_SYNC_PATH,
            post(super::super::family_room::retry),
        )
        .route(
            wonton_protocol::MEMBERS_PATH,
            get(family::list).post(family::invite),
        )
        .route(
            wonton_protocol::JOIN_REQUESTS_PATH,
            get(super::super::join_requests::list),
        )
        .route(
            &wonton_protocol::join_request_approve_path("{id}"),
            post(super::super::join_requests::approve),
        )
        .route(
            &wonton_protocol::join_request_reject_path("{id}"),
            post(super::super::join_requests::reject),
        )
        .route(
            "/_wonton/api/members/{username}/pairing-code",
            post(family::pairing_code).delete(family::void_pairing_code),
        )
        .route(
            "/_wonton/api/members/{username}/remove",
            post(family::remove),
        )
        .route(
            "/_wonton/api/plugins/{id}/audience",
            get(plugin_audience::get).put(plugin_audience::put),
        )
        .route(
            "/_wonton/api/bots/{id}/{bot}/webui",
            get(super::super::bot_web::get),
        )
}
