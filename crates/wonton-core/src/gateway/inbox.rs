//! 收件箱接口（ADR-0119）：列表、详情、作答、已读、稍后、取消、页面和 worker 事件。
//!
//! 和确认卡片同一道门：主人令牌，或者经隧道的已配对设备。确认卡片投影成 `confirm` 条目，回答仍回到确认表。

mod access;
mod answer;
mod cards;
mod detail;
mod error;
mod list;
mod mark;
mod page;
mod worker;

use std::sync::Arc;

use super::Gateway;

pub(super) fn routes() -> axum::Router<Arc<Gateway>> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route(wonton_protocol::INBOX_PATH, get(list::list))
        .route(
            &format!("{}/{{id}}", wonton_protocol::INBOX_PATH),
            get(detail::detail),
        )
        .route(
            &format!("{}/{{id}}/answer", wonton_protocol::INBOX_PATH),
            post(answer::answer),
        )
        .route(
            &format!("{}/{{id}}/acknowledge", wonton_protocol::INBOX_PATH),
            post(mark::acknowledge),
        )
        .route(
            &format!("{}/{{id}}/read", wonton_protocol::INBOX_PATH),
            post(mark::read),
        )
        .route(
            &format!("{}/{{id}}/cancel", wonton_protocol::INBOX_PATH),
            post(mark::cancel),
        )
        .route(
            &format!("{}/{{id}}/snooze", wonton_protocol::INBOX_PATH),
            post(mark::snooze),
        )
        .route(
            &format!("{}/{{id}}/page", wonton_protocol::INBOX_PATH),
            get(page::page),
        )
        .route(
            wonton_protocol::INBOX_WORKERS_PATH,
            post(worker::worker_event),
        )
        .route(
            &format!("{}/{{worker_id}}", wonton_protocol::INBOX_WORKERS_PATH),
            get(worker::worker_answer),
        )
        .route(
            &format!(
                "{}/{{worker_id}}/resolve",
                wonton_protocol::INBOX_WORKERS_PATH
            ),
            post(worker::worker_resolve),
        )
}
