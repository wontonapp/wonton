use std::time::Instant;

use crate::app_lock::state::State;
use crate::home::write_private;

use super::{AppLockLink, LockMarker};

impl AppLockLink {
    /// 发布新状态，顺手把锁定标记写给通知扩展。标记写不进去只记日志：界面状态不受影响，
    /// 扩展那边宁可少露内容。
    pub(super) fn publish(&self, state: &State, now: Instant) {
        let view = state.view(now);
        // 没当场锁、宽限还在走时写截止时刻：进程随时可能被系统挂起，不能只靠定时器。
        self.write_marker(if view.locked {
            LockMarker {
                locked: true,
                locks_at_ms: 0,
            }
        } else {
            LockMarker {
                locked: false,
                locks_at_ms: state.deadline_ms(now),
            }
        });
        self.0.view.send_if_modified(|current| {
            let changed = *current != view;
            *current = view.clone();
            changed
        });
    }

    pub(super) fn write_marker(&self, marker: LockMarker) {
        let text = serde_json::to_vec(&marker)
            .expect("the lock marker is a plain value and always serializes");
        if let Err(error) = write_private(&self.0.marker, &text) {
            tracing::warn!(
                path = %self.0.marker.display(),
                "failed to write the app lock marker: {error}"
            );
        }
    }
}
