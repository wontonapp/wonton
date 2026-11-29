//! 远端 MCP 探测的结局：成功握手、鉴权归属、非 MCP 分类、失败清理、连不上和截止时间。
//!
//! 各行为分在 `probe/` 子模块，共用的截止时间预算在 `common`。

mod probe_support;
#[path = "probe_support/protocol_tests.rs"]
mod protocol_tests;

#[path = "probe/auth.rs"]
mod auth;
#[path = "probe/classification.rs"]
mod classification;
#[path = "probe/common.rs"]
mod common;
#[path = "probe/deadline.rs"]
mod deadline;
#[path = "probe/failures.rs"]
mod failures;
#[path = "probe/handshake.rs"]
mod handshake;
#[path = "probe/transport.rs"]
mod transport;
#[path = "probe/url.rs"]
mod url;
