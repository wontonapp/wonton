use wonton_protocol::media::{Backoff, MediaFailure, PauseReason, TaskId, TaskState};

use super::TaskServiceError;
use super::state::TaskService;

impl TaskService {
    /// 记一次失败。按 `backoff_is_retryable()` 分：还能自己好的进 `WaitingNetwork`，`retry_after_secs`
    /// 填好返回，调用方拿去发事件；不退避、次数用完或系统让暂停就停下。
    pub fn fail(
        &self,
        task: TaskId,
        mut failure: MediaFailure,
    ) -> Result<MediaFailure, TaskServiceError> {
        self.change(task, |task| {
            let backoff = failure.code.backoff();
            if backoff == Backoff::SystemPause {
                self.move_to(task, TaskState::Paused(PauseReason::SuspendedBySystem))?;
                task.next_attempt_at = None;
                return Ok(());
            }
            let delay = failure
                .code
                .backoff_is_retryable()
                .then(|| next_delay(backoff, task.retry_count, &failure))
                .flatten();
            match delay {
                Some((secs, counted)) => {
                    failure.retry_after_secs = Some(secs);
                    let at = (self.clock)().saturating_add(u64::from(secs));
                    self.move_to(task, TaskState::WaitingNetwork)?;
                    task.next_attempt_at = Some(at);
                    if counted {
                        task.retry_count = task.retry_count.saturating_add(1);
                    }
                }
                None => {
                    self.move_to(task, TaskState::Failed(failure.clone()))?;
                    task.next_attempt_at = None;
                }
            }
            Ok(())
        })?;
        Ok(failure)
    }
}

/// 这次失败之后等多久、算不算一次重试；`None` 是没得等，直接失败。
fn next_delay(backoff: Backoff, attempt: u8, failure: &MediaFailure) -> Option<(u32, bool)> {
    const STANDARD: [u32; 7] = [1, 2, 4, 8, 16, 32, 60];
    const THREE_TIMES: [u32; 3] = [1, 2, 4];
    let index = usize::from(attempt);
    match backoff {
        Backoff::None | Backoff::SystemPause => None,
        Backoff::Once => (attempt < 1).then_some((1, true)),
        Backoff::Standard => STANDARD.get(index).map(|secs| (*secs, true)),
        Backoff::ThreeTimes => THREE_TIMES.get(index).map(|secs| (*secs, true)),
        Backoff::RetryAfter => Some((failure.retry_after_secs.unwrap_or(1).max(1), false)),
    }
}
