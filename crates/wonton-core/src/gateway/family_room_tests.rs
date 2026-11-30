//! 家庭群的行为测试：批准后建群、成员与权限、失败重试、重启恢复、并发批准和群名。
//! 网关后面接假的 Tuwunel（`crate::matrix::fake`）。
//!
//! 各行为分在同名子模块，共用的网关夹具在 `common`。

#[path = "family_room_tests/common.rs"]
mod common;
#[path = "family_room_tests/concurrency.rs"]
mod concurrency;
#[path = "family_room_tests/failures.rs"]
mod failures;
#[path = "family_room_tests/joining.rs"]
mod joining;
#[path = "family_room_tests/marker.rs"]
mod marker;
#[path = "family_room_tests/membership.rs"]
mod membership;
#[path = "family_room_tests/names.rs"]
mod names;
#[path = "family_room_tests/restart.rs"]
mod restart;
