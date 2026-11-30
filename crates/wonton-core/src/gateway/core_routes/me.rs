use std::sync::Arc;

use axum::Router;
use axum::routing::get;

use super::super::{Gateway, me};

pub(super) fn me_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(wonton_protocol::ME_PATH, get(me::read).put(me::save))
        .route(
            wonton_protocol::MY_PRIVATE_BOT_PATH,
            get(super::super::private_bot::read),
        )
}
