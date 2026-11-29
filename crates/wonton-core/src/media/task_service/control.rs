use wonton_protocol::media::{PauseReason, TaskId, TaskState};

use super::TaskServiceError;
use super::state::TaskService;

impl TaskService {
    pub fn pause(&self, task: TaskId, reason: PauseReason) -> Result<(), TaskServiceError> {
        self.change(task, |task| {
            self.move_to(task, TaskState::Paused(reason.clone()))?;
            task.next_attempt_at = None;
            Ok(())
        })?;
        Ok(())
    }

    /// 暂停或等条件的任务回队；到点重试也用它。已在排队的不动。
    pub fn resume(&self, task: TaskId) -> Result<(), TaskServiceError> {
        self.change(task, |task| {
            if task.state != TaskState::Queued {
                self.move_to(task, TaskState::Queued)?;
            }
            task.next_attempt_at = None;
            Ok(())
        })?;
        Ok(())
    }

    pub fn cancel(&self, task: TaskId) -> Result<(), TaskServiceError> {
        self.change(task, |task| {
            self.move_to(task, TaskState::Cancelled)?;
            task.next_attempt_at = None;
            Ok(())
        })?;
        Ok(())
    }
}
