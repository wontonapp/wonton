//! 扫码配对的线协议，规则见 ADR-0009 的“接口：扫码配对”。
//!
//! - 二维码里是一个 [`PairingCode`]：`wonton://pair?…`，带服务端的地址、基础域名、核心地址和一次性的配对密钥。
//! - 还没登记的设备用 [`PAIR_ALPN`] 连上服务端，开一条双向流，写入 JSON 的 [`PairRequest`] 后结束发送；服务端回
//!   JSON 的 [`PairResponse`] 后结束。消息都不超过 [`MAX_MESSAGE_LEN`] 字节。配对成功时，服务端已经按 QUIC 握手
//!   认证过的 endpoint ID 登记了这台设备，设备随后改用隧道的 ALPN 连接。
//!
//! 码的编解码和解析错误在 `code`，一次性密钥在 `secret`，线消息（ALPN、上限、请求与回应）在 `wire`，设备一侧在
//! `client`，服务端在 `server`；这里只留 re-export。

mod client;
mod code;
mod secret;
mod server;
mod wire;

#[cfg(test)]
#[path = "pair_tests.rs"]
mod tests;

pub use client::{PAIR_TIMEOUT, pair, pair_with_timeout};
pub use code::{InvalidCode, PairingCode};
pub use secret::{PairingSecret, SECRET_LEN};
pub use server::{PairHandler, PairProtocol};
pub use wire::{MAX_MESSAGE_LEN, PAIR_ALPN, PairRequest, PairResponse, RejectReason};
