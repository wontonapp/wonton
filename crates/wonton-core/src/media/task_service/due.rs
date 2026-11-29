use wonton_protocol::media::MediaTask;

use super::TaskServiceError;
use super::state::TaskService;

impl TaskService {
    /// 到点该重试的任务，按到点先后。
    ///
    /// 只查不认领：返回的任务仍是 `WaitingNetwork`，调用方要自己 [`Self::resume`] 再执行；没 `resume`
    /// 之前再查还会拿到。
    pub fn due(&self, at: u64) -> Result<Vec<MediaTask>, TaskServiceError> {
        Ok(self.store.due_tasks(at)?)
    }
}
