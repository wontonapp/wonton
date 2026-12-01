//! 服务器配对（ADR-0050）：一台服务器的主人出码，另一台的主人扫码或粘贴，出码方的主人点同意后，
//! 两台服务器的 Matrix 联邦才经 iroh 互通。线协议的形状照设备的扫码配对（[`crate::pair`]）。
//!
//! - 二维码里是一个 [`PeerPairingCode`]：`wonton://peer?…`，带出码方的 endpoint ID、中继地址、Matrix
//!   服务器名和长期有效的请求令牌。不带直连地址：码会发到群里，带了就等于把本机的公网地址给了每个看到的人。
//! - 扫码方经 [`PEER_PAIR_ALPN`] 连出码方，发 JSON 的 [`PeerMessage::Scan`]（出示令牌、自己的服务器名、
//!   主人的用户 ID 和显示名、能被回连的地址）；出码方回 JSON 的 [`PeerReply`]：等主人同意（附自己的同样几项），
//!   或者拒绝的原因。
//! - 请求没有过期时间，所以扫码方自己来问结果：[`PeerMessage::Outcome`] 回等待中、已同意、已拒绝或不认识。
//! - 出码方的主人点了同意或拒绝后，出码方也连回扫码方（地址来自扫码请求），发 JSON 的
//!   [`PeerMessage::Decision`]；扫码方只接受它扫过的那个 endpoint ID（[`PeerPairHandler::expecting_decision`]
//!   说了算）发来的结果。任何一方删配对时发 [`PeerMessage::Removed`]，尽力而为，对方离线时靠联邦握手被拒兜底。
//! - 配对成立后两端互换自签叶证书（ADR-0112）：[`PeerMessage::Certificate`] 带整张 DER 和公钥的 SPKI
//!   SHA-256，收到就钉；`ack` 为真时是对对方最近一条的回执。轮换时新旧一起给，回执到了只留新的。

pub(crate) mod client;
pub(crate) mod server;

mod certificate;
mod code;
mod identity;
mod message;
mod token;

pub use certificate::PeerCertificate;
pub use client::{
    ask_outcome, deliver_certificate, deliver_decision, notify_removed, scan, scan_to,
};
pub use code::{InvalidPeerCode, PeerPairingCode};
pub use identity::PeerIdentity;
pub use message::{PeerMessage, PeerRejectReason, PeerReply};
pub use server::{PeerPairHandler, PeerPairProtocol};
pub use token::PeerPairToken;

#[cfg(test)]
mod certificate_tests;

#[cfg(test)]
mod code_tests;

#[cfg(test)]
mod fixtures;

#[cfg(test)]
mod identity_tests;

#[cfg(test)]
mod message_tests;

#[cfg(test)]
mod token_tests;

/// 服务器配对协议的 ALPN，和隧道、设备配对、联邦挂在同一个 endpoint 上。协议不兼容地变化时升级末尾的版本号。
pub const PEER_PAIR_ALPN: &[u8] = b"wonton/peer/1";

/// 请求、回应和通知的长度上限，和设备配对一致：多余的字节占不住内存。
pub const MAX_MESSAGE_LEN: usize = 4096;

/// 二维码里的配对码版本。格式不兼容地变化时加一，旧 App 认出来后提示更新，而不是当成坏码。
const CODE_VERSION: &str = "1";

/// 请求令牌的字节数。128 位随机数猜不中，服务端不用为它限速。
pub const TOKEN_LEN: usize = 16;
