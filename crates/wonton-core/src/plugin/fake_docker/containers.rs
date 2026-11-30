//! `/containers...` 的端点：创建、更新、启停、删除、查询、等待、日志、exec、归档。

mod faults;
mod fixtures;
mod inspect;
mod lifecycle;
mod observe;
mod route;

pub(super) use route::containers;
