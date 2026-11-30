use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use wonton_protocol::media::{
    IllegalTransition, MediaFailure, MediaFailureCode, PlaybackSession, PlaybackSessionId,
    StopReason, TaskState,
};

use super::super::store::Store;

/// 位置上报间隔：同一会话两次落库至少隔这么久，`pause`/`seek`/`stop` 不受限。
pub(super) const PROGRESS_INTERVAL_MS: u64 = 5_000;

/// 真实的毫秒级 Unix 时钟，节流基准用它。
pub fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

/// 播放会话的状态机，落库到 [`Store`]。
pub struct SessionService {
    pub(super) store: Arc<Store>,
    pub(super) clock: fn() -> u64,
    /// 每条会话上一次落了位置上报的墙钟；不从库里读，核心重启后第一条上报直接落。
    pub(super) last_progress: Mutex<HashMap<PlaybackSessionId, u64>>,
}

impl SessionService {
    pub fn new(store: Arc<Store>) -> Self {
        Self::with_clock(store, unix_now_ms)
    }

    /// 注入时钟；测试用它推时间。
    pub fn with_clock(store: Arc<Store>, clock: fn() -> u64) -> Self {
        Self {
            store,
            clock,
            last_progress: Mutex::new(HashMap::new()),
        }
    }
}

impl SessionService {
    pub(super) fn throttled(&self, session: PlaybackSessionId, wall_clock: u64) -> bool {
        match self.last_progress.lock().unwrap().get(&session) {
            Some(last) => wall_clock < last.saturating_add(PROGRESS_INTERVAL_MS),
            None => false,
        }
    }

    pub(super) fn mark_progress(&self, session: PlaybackSessionId, wall_clock: u64) {
        self.last_progress
            .lock()
            .unwrap()
            .insert(session, wall_clock);
    }
}

pub(super) fn is_active(session: &PlaybackSession) -> bool {
    session.stop_reason.is_none() && !session.state.is_terminal()
}

pub(super) fn clamp_to_duration(session: &PlaybackSession, position_ms: u64) -> u64 {
    match session.plan.as_ref().map(|plan| plan.duration_ms) {
        Some(duration) if duration > 0 => position_ms.min(duration),
        _ => position_ms,
    }
}

/// 停播原因对应的终态；`Finished`/`Error` 从暂停、等条件过来时先回 `Running` 再走。认不得的原因按
/// `Cancelled` 收尾：核心说了也不算完成或失败，原值留在 `stop_reason` 里给上层看。
pub(super) fn stopped_state(
    from: &TaskState,
    reason: &StopReason,
) -> Result<TaskState, IllegalTransition> {
    let to = match reason {
        StopReason::Finished => TaskState::Done,
        StopReason::Error => TaskState::Failed(MediaFailure {
            code: MediaFailureCode::UpstreamError,
            message: "播放出错".into(),
            retry_after_secs: None,
        }),
        StopReason::User
        | StopReason::Agent
        | StopReason::TakenOver
        | StopReason::Removed
        | StopReason::Other(_) => TaskState::Cancelled,
    };
    if matches!(from, TaskState::Other(_)) {
        return Ok(to);
    }
    if matches!(to, TaskState::Done | TaskState::Failed(_))
        && matches!(
            from,
            TaskState::Paused(_) | TaskState::WaitingNetwork | TaskState::WaitingPower
        )
    {
        return from.clone().transition(TaskState::Running)?.transition(to);
    }
    from.clone().transition(to)
}
