use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use wonton_protocol::media::{MediaTask, TaskId, TaskState};

use super::super::store::Store;
use super::TaskServiceError;

/// 真实的秒级 Unix 时钟。
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}
/// 任务的状态机，落库到 [`Store`]。
pub struct TaskService {
    pub(super) store: Arc<Store>,
    pub(super) clock: fn() -> u64,
}

impl TaskService {
    pub fn new(store: Arc<Store>) -> Self {
        Self::with_clock(store, unix_now)
    }

    /// 注入时钟；测试用它推时间。
    pub fn with_clock(store: Arc<Store>, clock: fn() -> u64) -> Self {
        Self { store, clock }
    }

    pub(in crate::media) fn store(&self) -> &Store {
        &self.store
    }

    /// 读、改、带状态与计数比较再写；写不动说明被别处改了，重读重来一次。
    pub(in crate::media) fn change(
        &self,
        id: TaskId,
        mut change: impl FnMut(&mut MediaTask) -> Result<(), TaskServiceError>,
    ) -> Result<MediaTask, TaskServiceError> {
        for _ in 0..2 {
            let mut task = self.store.task_any(id)?;
            let expected = task.state.clone();
            let expected_retry_count = task.retry_count;
            change(&mut task)?;
            if self
                .store
                .save_task(&task, &expected, expected_retry_count)?
            {
                return Ok(task);
            }
        }
        Err(TaskServiceError::ConcurrentChange { task: id })
    }

    pub(in crate::media) fn move_to(
        &self,
        task: &mut MediaTask,
        to: TaskState,
    ) -> Result<(), TaskServiceError> {
        task.state = task.state.clone().transition(to)?;
        Ok(())
    }
}
