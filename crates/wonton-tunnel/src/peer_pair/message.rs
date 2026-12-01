//! 一端发给另一端的消息、应答和拒绝原因。

use serde::{Deserialize, Serialize};

use super::{PeerCertificate, PeerIdentity, PeerPairToken};

/// 一端经 [`PEER_PAIR_ALPN`](super::PEER_PAIR_ALPN) 发给另一端的消息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PeerMessage {
    /// 扫码方出示令牌和自己的身份，请出码方记下这条请求。
    Scan {
        token: PeerPairToken,
        /// 扫码方的身份：服务器名、主人和回连地址。
        #[serde(flatten)]
        identity: PeerIdentity,
    },
    /// 扫码方来问自己那条请求的结果。谁问由 QUIC 握手认证的 endpoint ID 认，不用再报。
    Outcome,
    /// 出码方把主人的决定告诉扫码方。
    Decision {
        /// 主人点的是同意（`true`）还是拒绝（`false`）。
        approved: bool,
        /// 出码方的身份：服务器名、主人和回连地址。同意后两台服务器各记一条配对。
        #[serde(flatten)]
        identity: PeerIdentity,
    },
    /// 一方删了和另一方的配对（ADR-0050）：尽力而为的通知，对方离线时靠联邦握手被拒兜底。
    Removed { server_name: String },
    /// 一方出示自己的自签叶证书（ADR-0112）：配对成立后互换，轮换时新旧一起发。
    /// `ack` 为真时同时是对对方最近一条 `Certificate` 的回执，对方收下后只留这一张新叶。
    Certificate {
        #[serde(flatten)]
        certificate: PeerCertificate,
        /// 这条是在回执对方刚发来的证书。
        #[serde(default)]
        ack: bool,
    },
}

/// 对 [`PeerMessage`] 的应答。`Error` 的原因 [`PeerRejectReason`] 对上设备配对的 [`crate::pair::RejectReason`]
/// 的用法：App 和核心按它提示主人该做什么。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum PeerReply {
    /// 令牌是对的，请求记下了，等主人同意；附出码方的身份。
    AwaitingApproval {
        #[serde(flatten)]
        identity: PeerIdentity,
    },
    /// 问结果：请求还在等主人。
    Pending,
    /// 问结果：主人同意了，附出码方的身份。两边互相发了请求时，扫码那一步也直接回这个。
    Approved {
        #[serde(flatten)]
        identity: PeerIdentity,
    },
    /// 问结果：主人拒绝了。
    Declined,
    /// 问结果：这台服务器没有这个 endpoint ID 发来的请求（重置过码，或者已经处理掉了）。
    UnknownRequest,
    /// 决定已送达，或者删除通知已收下。
    Ok,
    Error {
        reason: PeerRejectReason,
        /// 给人看的说明。
        message: String,
    },
}

/// 出码方拒绝一次扫码的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerRejectReason {
    /// 令牌不对：对方拿的是重置前的码，要一张新的。
    CodeRevoked,
    /// 主人拒绝过这台服务器，还没撤销。
    Rejected,
    /// 待处理的请求满了，或者这一小时收得太多。
    TooManyRequests,
    /// 这台服务器的名字已经被另一个 endpoint 占用（已经配对过）。
    AlreadyPaired,
    /// 扫了自己的服务器。
    SelfPairing,
    /// 请求不合规（格式不对、太长）。
    BadRequest,
    /// 出码方自己出错了，稍后再试。
    ServerError,
    /// 比这个核心新的服务端给出的原因。
    #[serde(other)]
    Other,
}
