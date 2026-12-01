//! 配对接口的错误映射。

use wonton_protocol::PeerError;
use wonton_tunnel::peer_pair::PeerRejectReason;

use super::super::PeerStoreError;

/// 出码方的拒绝原因映射成配对接口的错误类别（`wonton-protocol` 的 `PeerError`）。
pub(in crate::peers) fn reject_to_peer_error(reason: PeerRejectReason) -> PeerError {
    match reason {
        PeerRejectReason::CodeRevoked => PeerError::CodeRevoked,
        PeerRejectReason::Rejected => PeerError::PeerRejected,
        PeerRejectReason::TooManyRequests => PeerError::TooManyRequests,
        PeerRejectReason::AlreadyPaired => PeerError::AlreadyPaired,
        PeerRejectReason::SelfPairing => PeerError::SelfPairing,
        // 请求不合规：码不可信，一律按“码读不懂”说清。
        PeerRejectReason::BadRequest => PeerError::CodeInvalid,
        // 出码方自己出错、比这个核心新的原因：如实归到“其他”。
        PeerRejectReason::ServerError | PeerRejectReason::Other => PeerError::Other,
    }
}

pub(in crate::peers) fn storage_failed(error: PeerStoreError, message: &str) -> PeerError {
    tracing::error!(error = %error, "{message}");
    PeerError::Other
}
