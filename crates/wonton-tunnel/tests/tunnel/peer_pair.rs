//! 服务器配对的行为测试：两台“服务器”都在本机进程内，各自一个 endpoint 和服务器配对协议；
//! 配对业务（令牌、请求表、回答）用测试里的替身处理方模拟。不依赖外网和 Docker。
//!
//! 码里只有中继，测试的 endpoint 不开中继，所以都用 `scan_to` 直接连对方的套接字；码本身的形状单独测。
//!
//! 按行为分在子模块里；替身处理方和本机服务器这些共用夹具在 `common`、`servers`。

#[path = "peer_pair/certificate.rs"]
mod certificate;
#[path = "peer_pair/code.rs"]
mod code;
#[path = "peer_pair/common.rs"]
mod common;
#[path = "peer_pair/decision.rs"]
mod decision;
#[path = "peer_pair/dialback.rs"]
mod dialback;
#[path = "peer_pair/outcome.rs"]
mod outcome;
#[path = "peer_pair/scan.rs"]
mod scan;
#[path = "peer_pair/servers.rs"]
mod servers;
