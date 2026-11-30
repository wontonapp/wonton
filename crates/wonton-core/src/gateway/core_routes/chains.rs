use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};

use super::super::Gateway;

/// 调用链（ADR-0061 第 10 节）：App 的列表长轮询、停链、改上限和并发。账本没接上时各自的处理如实报不可用。
pub(super) fn chain_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            wonton_protocol::AGENT_CHAINS_API_PATH,
            get(super::super::agent_chains_api::list),
        )
        .route(
            &wonton_protocol::agent_chain_stop_path("{chain}"),
            post(super::super::agent_chains_api::stop),
        )
        .route(
            wonton_protocol::AGENT_SETTINGS_PATH,
            get(super::super::agent_chains_api::settings),
        )
        .route(
            wonton_protocol::AGENT_LIMITS_PATH,
            put(super::super::agent_chains_api::set_limits).layer(DefaultBodyLimit::max(4 << 10)),
        )
}
