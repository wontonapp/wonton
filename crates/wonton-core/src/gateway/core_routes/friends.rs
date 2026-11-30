use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post, put};

use super::super::{Gateway, friends};

/// 好友名单和联邦黑名单（ADR-0051）。个人屏蔽走 Matrix 账号数据，不在这里。
pub(super) fn friend_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route("/_wonton/api/friends", get(friends::list))
        .route(
            "/_wonton/api/friends/{user_id}",
            put(friends::accept).delete(friends::remove),
        )
        .route(
            "/_wonton/api/federation-blocks/{server_name}",
            post(friends::block_server).delete(friends::unblock_server),
        )
}
