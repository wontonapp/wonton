//! 访客链接的入口和接口行为：只给声明了的插件建、有效期和条数上限、Cookie 交换、路径范围、
//! 身份头清洗、收回和过期断连接。
//!
//! 各行为分在同名子模块，共用的插件清单、请求与连接夹具放在 `common`。

#[path = "clients_guest_entry_tests/common.rs"]
mod common;

#[path = "clients_guest_entry_tests/creation.rs"]
mod creation;

#[path = "clients_guest_entry_tests/exchange.rs"]
mod exchange;

#[path = "clients_guest_entry_tests/forwarding.rs"]
mod forwarding;

#[path = "clients_guest_entry_tests/limits.rs"]
mod limits;

#[path = "clients_guest_entry_tests/scope.rs"]
mod scope;

#[path = "clients_guest_entry_tests/upgrade.rs"]
mod upgrade;
