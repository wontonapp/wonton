//! 会话和流程的来回：当前会话还对不对、快照是否还在进行、没准备好时的错误，以及新一轮的 ID。

use std::sync::{Arc, Weak};

use wonton_matrix::MatrixSession;
use wonton_protocol::{CoreError, VerificationStage};

use super::super::ChatLink;
use super::super::lock;

pub(in crate::chat) fn current_link(
    chat: &Weak<ChatLink>,
    session: &Arc<MatrixSession>,
) -> Option<Arc<ChatLink>> {
    let link = chat.upgrade()?;
    current_session(&link, session).then_some(link)
}

/// 会话还是当前登录的这一个吗？断线重连会换会话并中止旧任务；旧任务里在途的 SDK 调用
/// 返回后不能把旧会话的结果写进现在的视图。
pub(super) fn current_session(link: &ChatLink, session: &Arc<MatrixSession>) -> bool {
    lock(&link.session)
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, session))
}

pub(in crate::chat) fn active(stage: &VerificationStage) -> bool {
    !matches!(
        stage,
        VerificationStage::Done | VerificationStage::Cancelled { .. }
    )
}

pub(super) fn unavailable() -> CoreError {
    CoreError::NotReady {
        reason: "Device verification is not ready for this operation".into(),
    }
}

pub(in crate::chat) fn attempt_id() -> Result<String, CoreError> {
    let mut id = [0u8; 16];
    getrandom::fill(&mut id).map_err(|error| CoreError::Upstream {
        reason: error.to_string(),
    })?;
    Ok(format!("attempt-{:032x}", u128::from_ne_bytes(id)))
}
