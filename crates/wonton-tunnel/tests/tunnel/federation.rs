//! 联邦转发的行为测试：两台“服务器”都在本机进程内，各自一个 endpoint、入站协议和出站转发器；
//! Tuwunel 用本机 TCP 连接模拟，上游是回环上的记录/回显服务。不依赖外网和 Docker。
//!
//! 按行为分在子模块里；服务器、上游和线上读写的共用夹具在 `common`、`peer`。

#[path = "federation/allowlists.rs"]
mod allowlists;
#[path = "federation/common.rs"]
mod common;
#[path = "federation/discovery.rs"]
mod discovery;
#[path = "federation/forwarding.rs"]
mod forwarding;
#[path = "federation/peer.rs"]
mod peer;
#[path = "federation/peer_status.rs"]
mod peer_status;
#[path = "federation/probing.rs"]
mod probing;
#[path = "federation/refusals.rs"]
mod refusals;
