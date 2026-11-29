use wonton_matrix::Error;
use wonton_protocol::{ChatFailure, CoreError};

use super::text::not_connected;

/// Matrix 错误的原因。
pub(crate) fn failure(error: &Error) -> ChatFailure {
    match error {
        Error::Transport(_) => ChatFailure::TransportUnavailable,
        Error::Unauthorized { .. } => ChatFailure::Unauthorized,
        // 不让做这件事（没有权限、对方屏蔽、联邦不通），登录还有效，不能说成登录失效。
        Error::Forbidden { .. } => ChatFailure::Forbidden,
        Error::NotReady(_) => ChatFailure::NotReady,
        Error::NotInvited(_) | Error::Upstream(_) | Error::CommentNotSent(_) => {
            ChatFailure::Upstream
        }
        Error::InvalidInput(_)
        | Error::NotInTimeline(_)
        | Error::TooLarge(_)
        | Error::UnsupportedType(_)
        | Error::ReplyTarget(_) => ChatFailure::InvalidInput,
    }
}

/// 直接返回给壳的 Matrix 错误。
pub(crate) fn core_error(error: &Error) -> CoreError {
    let reason = error.to_string();
    core_failure(failure(error), reason)
}

/// 类别换成直接返回给壳的错误：连不上说统一的那句话，其余保留原文。核心自己判出的跨服务器原因
/// （对方没配对、对方公网关）也从这里过，不并成“服务器出错”。
pub(crate) fn core_failure(failure: ChatFailure, reason: String) -> CoreError {
    match failure {
        ChatFailure::TransportUnavailable => CoreError::TransportUnavailable {
            reason: not_connected(),
        },
        ChatFailure::PeerPublicAccessOff => CoreError::TransportUnavailable { reason },
        ChatFailure::Unauthorized => CoreError::Unauthorized { reason },
        ChatFailure::Forbidden => CoreError::Forbidden { reason },
        ChatFailure::ServerNotPaired => CoreError::NotReady { reason },
        ChatFailure::NotReady => CoreError::NotReady { reason },
        ChatFailure::Upstream | ChatFailure::Other => CoreError::Upstream { reason },
        ChatFailure::InvalidInput => CoreError::InvalidInput { reason },
    }
}
