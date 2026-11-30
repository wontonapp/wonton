use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post, put};

use super::super::{Gateway, confirmations, tool_policy};

/// 确认卡片，和主人对确认的放宽（ADR-0016、ADR-0024）。
pub(super) fn confirmation_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route("/_wonton/confirmations/{id}", post(confirmations::answer))
        .route(
            "/_wonton/confirmations/{id}/window",
            delete(confirmations::stop_window),
        )
        .route("/_wonton/api/confirmations", get(confirmations::pending))
        .route("/_wonton/api/confirmations/{id}", get(confirmations::card))
        .route(
            "/_wonton/api/plugins/{id}/tool-policy",
            get(tool_policy::view),
        )
        .route(
            "/_wonton/api/plugins/{id}/tool-policy/always/{caller}",
            put(tool_policy::always).delete(tool_policy::always),
        )
        .route(
            "/_wonton/api/plugins/{id}/tool-policy/allow-all/{caller}",
            put(tool_policy::allow_all).delete(tool_policy::allow_all),
        )
        .route(
            "/_wonton/api/plugins/{id}/tool-policy/read-only/{tool}",
            put(tool_policy::read_only).delete(tool_policy::read_only),
        )
        .route(
            "/_wonton/api/plugins/{id}/tool-policy/danger/{caller}",
            put(tool_policy::danger).delete(tool_policy::danger),
        )
        .route(
            "/_wonton/api/plugins/{id}/takeover",
            put(tool_policy::takeover).delete(tool_policy::takeover),
        )
}
