//! 联邦出站的 TLS 终结（ADR-0112）：对本机 Tuwunel 当 TLS 服务端（出示本机 CA 签的证书），对对方当
//! TLS 客户端（根库只放钉住的叶，并单独比 SPKI）。入站的对应一半在另一张卡里；这里的对端用一个
//! 接受 `Forward` 流之后自己做 TLS 服务端的假核心模拟。
//!
//! 按行为分在子模块里；假核心、Tuwunel 写法和共用的 CA、证书、转发器夹具分别在 `peer`、`client`、
//! `common`。

#[path = "federation_tls/client.rs"]
mod client;
#[path = "federation_tls/common.rs"]
mod common;
#[path = "federation_tls/peer.rs"]
mod peer;
#[path = "federation_tls/pending.rs"]
mod pending;
#[path = "federation_tls/pinned.rs"]
mod pinned;
#[path = "federation_tls/success.rs"]
mod success;
