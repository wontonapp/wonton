use wonton_protocol::media::{IllegalTransition, PlaybackSessionId};

use super::super::store::MediaStoreError;

#[derive(Debug, thiserror::Error)]
pub enum SessionServiceError {
    #[error(transparent)]
    Store(#[from] MediaStoreError),
    #[error(transparent)]
    Transition(#[from] IllegalTransition),
    #[error("会话 {session} 被别处连改，重读后仍没落库")]
    ConcurrentChange { session: PlaybackSessionId },
    #[error("这一版核心不认识控制动作 {0}")]
    UnsupportedControl(String),
    #[error("队列只有 {len} 项，没有第 {index} 项")]
    QueueIndex { index: usize, len: usize },
}
