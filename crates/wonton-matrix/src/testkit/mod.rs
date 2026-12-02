//! 测试用的 Tuwunel、模拟核心的签发与管理，以及等待异步结果的工具。
//!
//! 只在 `testkit` 特性下编译，给本 crate 和客户端核心的集成测试共用；App 不启用。

mod admin;
mod call;
mod container;
mod content;
mod issuer;
mod keys;
mod push;
mod random;
mod relay;
mod server;
mod session;
mod store;
mod to_device;
mod wait;

use std::path::PathBuf;

use testcontainers::{ContainerAsync, GenericImage};

pub(crate) use self::wait::WAIT;
pub use self::{
    admin::{Admin, diagnose_live_session},
    issuer::{Claims, Issuer, now},
    push::{PushGateway, Received},
    random::{random_bytes, random_hex, unique},
    relay::Relay,
    to_device::ToDeviceHold,
    wait::{eventually, wait_for_room},
};

/// 一台供测试使用的 Tuwunel，以及持有它签发密钥的“核心”。
pub struct TestServer {
    pub url: String,
    pub issuer: Issuer,
    registration_secret: Option<String>,
    _container: Option<ContainerAsync<GenericImage>>,
}

/// 测试结束时删除的 SQLite 存储目录。口令在创建时定下，重启后用同一个口令打开。
pub struct TempStore {
    path: PathBuf,
    passphrase: String,
}
