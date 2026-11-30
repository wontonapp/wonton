use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post};

use super::super::{Gateway, peers};

/// 服务器配对的管理接口（ADR-0050）。
pub(super) fn peer_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            wonton_protocol::PEERS_PATH,
            get(peers::list).post(peers::scan),
        )
        .route(&wonton_protocol::peer_code_path(), get(peers::code))
        .route(
            &wonton_protocol::peer_code_reset_path(),
            post(peers::reset_code),
        )
        .route(
            &wonton_protocol::peer_request_approve_path("{id}"),
            post(peers::approve),
        )
        .route(
            &wonton_protocol::peer_request_reject_path("{id}"),
            post(peers::reject),
        )
        .route(
            &wonton_protocol::peer_rejected_path("{id}"),
            delete(peers::unreject),
        )
        .route(
            &wonton_protocol::peer_path("{server_name}"),
            delete(peers::remove),
        )
}
