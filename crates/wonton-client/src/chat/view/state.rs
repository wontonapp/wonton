use wonton_matrix::{Recovery, SendStatus, Verification};
use wonton_protocol::{DeviceVerification, MessageStatus, RecoveryStatus, SendState};

pub(super) fn send_state(status: SendStatus) -> SendState {
    match status {
        // 字节都交给了服务器、还在等服务器收下事件时不再给比例：界面写“已保存，等待送达”，
        // 别把 100% 停在气泡上冒充还在传。
        SendStatus::Sending { progress } => SendState::Sending {
            progress: progress.and_then(|p| {
                (p.total > 0 && p.current < p.total)
                    .then(|| (p.current as f64 / p.total as f64) as f32)
            }),
        },
        SendStatus::Sent => SendState::Sent,
        SendStatus::Failed {
            failure,
            error,
            recoverable,
        } => SendState::Failed {
            failure,
            details: Some(error),
            recoverable,
        },
    }
}

/// 自己发出去的消息：有人读过画双勾，否则单勾（ADR-0109 第 3 节）。在发和失败的由 `send_state` 画。
pub(super) fn own_status(
    is_own: bool,
    send_state: &SendState,
    read: bool,
) -> Option<MessageStatus> {
    (is_own && matches!(send_state, SendState::Sent)).then_some(if read {
        MessageStatus::Read
    } else {
        MessageStatus::Sent
    })
}

pub(crate) fn verification(verification: Verification) -> DeviceVerification {
    match verification {
        Verification::Unknown => DeviceVerification::Unknown,
        Verification::Verified => DeviceVerification::Verified,
        Verification::Unverified => DeviceVerification::Unverified,
    }
}

pub(crate) fn recovery(recovery: Recovery) -> RecoveryStatus {
    match recovery {
        Recovery::Unknown => RecoveryStatus::Unknown,
        Recovery::Disabled => RecoveryStatus::Disabled,
        Recovery::Enabled => RecoveryStatus::Enabled,
        Recovery::Incomplete => RecoveryStatus::Incomplete,
    }
}
