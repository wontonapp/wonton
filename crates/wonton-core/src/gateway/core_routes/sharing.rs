use std::sync::Arc;

use axum::Router;
use axum::routing::{post, put};

use super::super::Gateway;

/// Owner-managed sharing; invitations remain standard Matrix requests (ADR-0051).
pub(super) fn sharing_routes() -> Router<Arc<Gateway>> {
    use super::super::sharing::api;

    Router::new()
        .route("/_wonton/api/shares", post(api::create))
        .route(
            "/_wonton/api/shares/{id}",
            put(api::update).delete(api::revoke),
        )
}
