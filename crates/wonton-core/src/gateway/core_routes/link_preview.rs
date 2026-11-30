use std::sync::Arc;

use axum::Router;
use axum::routing::get;

use super::super::Gateway;

/// 链接预览（ADR-0065）：核心去取网页摘要和预览图。
pub(super) fn link_preview_routes() -> Router<Arc<Gateway>> {
    Router::new()
        .route(
            wonton_protocol::LINK_PREVIEW_PATH,
            get(super::super::link_preview::preview),
        )
        .route(
            &wonton_protocol::link_preview_image_path("{id}"),
            get(super::super::link_preview::image),
        )
}
