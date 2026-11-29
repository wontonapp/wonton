use wonton_protocol::media::{
    IllegalTransition, ItemState, MediaTask, Progress, TaskId, TaskState, TaskTarget, new_task_id,
};

use super::TaskServiceError;
use super::state::TaskService;

impl TaskService {
    /// 终态任务再跑一次：新任务号，`retry_of` 指回去，计数与进度清零。一个任务只重试出一条：已经重试过
    /// 的回早先那条，连点不多开；那条也失败了，要重试的是它。
    pub fn retry(&self, task: TaskId) -> Result<MediaTask, TaskServiceError> {
        let old = self.store.task_any(task)?;
        if !old.state.is_terminal() {
            return Err(IllegalTransition {
                from: old.state,
                to: TaskState::Queued,
            }
            .into());
        }
        let mut target = old.target;
        if let TaskTarget::Upload(items) = &mut target {
            for item in items {
                item.state = ItemState::Queued;
                item.upload_offset = 0;
            }
        }
        let new = MediaTask {
            id: new_task_id(),
            kind: old.kind,
            person: old.person,
            device: old.device,
            target,
            state: TaskState::Queued,
            progress: Progress {
                done: 0,
                total: old.progress.total,
                unit: old.progress.unit,
            },
            retry_count: 0,
            retry_of: Some(old.id),
            next_attempt_at: None,
            created_at: (self.clock)().saturating_mul(1_000),
            partial_failures: Vec::new(),
        };
        let created = self.store.create_retry(&new)?;
        if created.id != new.id {
            return Ok(created);
        }
        // 点名或首次选定的那家跟着走：重试不重新挑，免得换了一家。
        if let Some(provider) = self.store.task_provider(&new.person, old.id)? {
            self.store
                .bind_task_provider(&new.person, new.id, &provider)?;
        }
        Ok(new)
    }
}
