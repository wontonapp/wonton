//! 打开主对话或旁聊的时间线。

use std::sync::Arc;

use wonton_matrix::{ChatRoom, Error, MatrixSession};

use super::TimelineKey;

/// 打开主对话或旁聊的时间线（ADR-0093 §4）。
pub(crate) async fn open_chat_room(
    session: &Arc<MatrixSession>,
    key: &TimelineKey,
) -> Result<ChatRoom, Error> {
    match key.thread() {
        Some(root) => session.watch_thread(&key.room_id, root).await,
        None => session.watch_main(&key.room_id).await,
    }
}
