use std::sync::Arc;

use axum::Router;
use axum::routing::{get, put};

use super::super::{Gateway, roles};

/// 角色和分配（ADR-0088）：建、改、删、给成员和好友分配、设默认邀请角色，都只收主人。
pub(super) fn role_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            wonton_protocol::ROLES_PATH,
            get(roles::list).post(roles::create),
        )
        .route(
            &wonton_protocol::role_path("{role_id}"),
            put(roles::update).delete(roles::delete),
        )
        .route(
            wonton_protocol::DEFAULT_INVITE_ROLE_PATH,
            put(roles::set_default),
        )
        .route(
            &wonton_protocol::member_role_path("{username}"),
            put(roles::assign_member),
        )
        .route(
            &wonton_protocol::friend_role_path("{user_id}"),
            put(roles::assign_friend),
        )
}
