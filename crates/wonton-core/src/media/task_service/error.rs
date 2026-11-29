use wonton_protocol::media::{IllegalTransition, MediaFailure, TaskId};

use super::super::store::MediaStoreError;

#[derive(Debug, thiserror::Error)]
pub enum TaskServiceError {
    #[error(transparent)]
    Store(#[from] MediaStoreError),
    #[error(transparent)]
    Transition(#[from] IllegalTransition),
    #[error("任务 {task} 连续两次被别处改掉，没能落库")]
    ConcurrentChange { task: TaskId },
    #[error("任务 {task} 不是上传，没有逐项条目")]
    NotUpload { task: TaskId },
    #[error("任务 {task} 里没有 {item} 这一项")]
    ItemNotFound { task: TaskId, item: String },
    /// 任务在 `Preparing` 被拒（配额放不下），已经落了 `Failed`，带着记到任务上的那个失败。
    #[error("{}", .0.message)]
    Refused(MediaFailure),
}
