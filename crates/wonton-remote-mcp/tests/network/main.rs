//! 远端 MCP 出网：地址策略、代理、直连固定、响应透传、生产配置、错误脱敏和 URL 校验。
//!
//! 各行为分在 `network/` 子模块，共用夹具在 `common`。

#[path = "../network_support/mod.rs"]
mod network_support;
#[cfg(target_os = "linux")]
#[path = "../network_support/tls_cases.rs"]
mod tls_cases;

mod address;
mod common;
mod errors;
mod pinning;
mod production;
mod response;
mod url;
