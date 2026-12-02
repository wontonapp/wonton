//! 网关入口的根级实现：按 Host 分发请求、认清请求来源和认人。

pub(super) mod addr;
pub(super) mod dispatch;
pub(super) mod matrix_id;
pub(super) mod person;
