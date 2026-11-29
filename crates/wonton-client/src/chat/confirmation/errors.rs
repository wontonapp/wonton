use wonton_l10n::l10n;
use wonton_protocol::{ChatFailure, ChatProblem, CoreError, WindowEnd};

use super::super::login::ErrorBody;
use crate::l10n::{CATALOG, language};

/// 核心的错误响应里的原话。
pub(super) fn error_message(status: u16, body: &[u8]) -> String {
    serde_json::from_slice::<ErrorBody>(body).map_or_else(
        |_| {
            l10n!(
                CATALOG,
                language(),
                "chat-confirmation-core-status",
                status = status
            )
        },
        |body| body.error.message,
    )
}

pub(super) fn failure_reason(status: u16) -> ChatFailure {
    match status {
        401 | 403 => ChatFailure::Unauthorized,
        400 => ChatFailure::InvalidInput,
        // 本地代理连不上隧道时回 502，并在 x-wonton-tunnel-error 里写明原因。
        502 => ChatFailure::TransportUnavailable,
        503 => ChatFailure::NotReady,
        _ => ChatFailure::Upstream,
    }
}

/// 回答失败的类别（给通知上写原因）。
pub(super) fn answer_error(problem: &ChatProblem) -> CoreError {
    let message = problem.message.clone();
    match problem.reason {
        ChatFailure::InvalidInput => CoreError::InvalidInput { reason: message },
        ChatFailure::NotReady => CoreError::NotReady { reason: message },
        ChatFailure::TransportUnavailable => CoreError::TransportUnavailable { reason: message },
        ChatFailure::ServerNotPaired => CoreError::NotReady { reason: message },
        ChatFailure::PeerPublicAccessOff => CoreError::TransportUnavailable { reason: message },
        ChatFailure::Unauthorized | ChatFailure::Forbidden => {
            CoreError::Unauthorized { reason: message }
        }
        ChatFailure::Upstream | ChatFailure::Other => CoreError::Upstream { reason: message },
    }
}

/// 放行时段结束后的那一行，和核心写的是同一句话（`chat-window-ended`）。
pub(super) fn ended_note(end: WindowEnd, allowed: Option<u32>) -> String {
    let reason = match end {
        WindowEnd::Expired => "expired",
        WindowEnd::Stopped => "stopped",
        WindowEnd::CoreRestarted => "restarted",
        WindowEnd::Unknown => "other",
    };
    l10n!(
        CATALOG,
        language(),
        "chat-window-ended",
        reason = reason,
        count = allowed.unwrap_or(0)
    )
}
