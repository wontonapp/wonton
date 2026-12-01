use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::Serialize;
use tokio::sync::watch;
use wonton_l10n::l10n;
use wonton_protocol::{AppLockTimeout, AppLockViewModel, CoreError};

use super::state::{SETTINGS_FILE, Settings, State, read_settings};
use crate::home::write_private;
use crate::l10n::{CATALOG, language};

mod publish;

/// 通知扩展（另一个进程）发通知前读的锁定标记，和设置文件放在一起（ADR-0102 §4）。
pub(super) const LOCKED_FILE: &str = "app-lock-locked.json";

/// 标记文件的格式。扩展把读不懂的标记当锁着，宁可少露内容。
///
/// iOS 后台进程几秒就挂起，tokio 定时器不保证跑到；宽限没走完时 `locked` 写 false 并带上
/// 到点自动算锁的墙钟毫秒（`locks_at_ms`），扩展按它自己判。没在等锁时 `locks_at_ms` 是 `u64::MAX`。
#[derive(Serialize)]
struct LockMarker {
    locked: bool,
    locks_at_ms: u64,
}

struct Inner {
    path: PathBuf,
    marker: PathBuf,
    state: Mutex<State>,
    view: watch::Sender<AppLockViewModel>,
    /// 写文件和发布新值是一步，否则并发时文件和状态可能停在不同的设置上。
    writing: Mutex<()>,
}

/// 整机一个，跟着核心走，不随服务器切换重建。
#[derive(Clone)]
pub(crate) struct AppLockLink(Arc<Inner>);

impl AppLockLink {
    pub(crate) fn new(data_dir: &Path) -> Self {
        let path = data_dir.join(SETTINGS_FILE);
        let marker = data_dir.join(LOCKED_FILE);
        let (settings, problem) = match read_settings(&path) {
            Ok(settings) => (settings.unwrap_or_default(), None),
            Err(reason) => {
                tracing::warn!("failed to read the app lock settings, using the default: {reason}");
                (Settings::default(), Some(reason))
            }
        };
        let state = State {
            enabled: settings.enabled,
            timeout: settings.timeout,
            // 启动必锁：进程能起来就是主人（或别人）刚打开 App。
            locked: settings.enabled,
            backgrounded_at: None,
            problem,
            epoch: 0,
            timer: None,
        };
        let initially_locked = state.locked;
        let link = Self(Arc::new(Inner {
            path,
            marker,
            view: watch::Sender::new(state.view(Instant::now())),
            state: Mutex::new(state),
            writing: Mutex::new(()),
        }));
        // 进程刚起来、订阅还没发出去时，扩展也可能正好收到推送，标记要先落地。
        link.write_marker(LockMarker {
            locked: initially_locked,
            locks_at_ms: if initially_locked { 0 } else { u64::MAX },
        });
        link
    }

    pub(crate) fn view(&self) -> AppLockViewModel {
        self.state().view(Instant::now())
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<AppLockViewModel> {
        self.0.view.subscribe()
    }

    /// 此刻锁没锁。通知走这里而不是订阅，定时器没跑到也按时刻算得准。
    pub(crate) fn is_locked(&self) -> bool {
        let now = Instant::now();
        let state = self.state();
        state.locked || state.due(now)
    }

    /// 写不了时返回 `Storage`，设置不变。开或关都要落盘成功才生效。
    pub(crate) fn set(&self, enabled: bool, timeout: AppLockTimeout) -> Result<(), CoreError> {
        let _writing = self.lock_writing();
        let text = serde_json::to_vec(&Settings { enabled, timeout })
            .expect("the app lock settings are plain values and always serialize");
        write_private(&self.0.path, &text).map_err(|error| CoreError::Storage {
            reason: l10n!(
                CATALOG,
                language(),
                "app-lock-write-failed",
                path = self.0.path.display().to_string(),
                reason = error.to_string()
            ),
        })?;
        let now = Instant::now();
        let mut state = self.state();
        state.enabled = enabled;
        state.timeout = timeout;
        state.problem = None;
        state.epoch += 1;
        // 关掉就放行；开着时主人正在设置页里，下一次进后台才锁。宽限改成短于已经过去的时间就当场锁上。
        if !enabled {
            state.locked = false;
            state.backgrounded_at = None;
        } else {
            state.locked |= state.due(now);
        }
        self.publish(&state, now);
        Ok(())
    }

    /// 壳的系统验证通过后调用。幂等。
    pub(crate) fn unlock(&self) {
        let now = Instant::now();
        let mut state = self.state();
        if !state.locked && !state.due(now) {
            return;
        }
        state.locked = false;
        // 解锁之后重新起算宽限：验证花的时间不算在后台里。
        state.backgrounded_at = None;
        state.epoch += 1;
        self.publish(&state, now);
    }

    /// App 进后台：开始算宽限，立即档当场锁上，其余档到点由定时器锁。`handle` 是当前作用域的运行时，
    /// 换服务器把它停掉时定时器一起没，回到前台按时刻算的结果照旧准。
    pub(crate) fn backgrounded(&self, handle: Option<tokio::runtime::Handle>) {
        let now = Instant::now();
        let mut state = self.state();
        if !state.enabled {
            return;
        }
        state.epoch += 1;
        let epoch = state.epoch;
        state.backgrounded_at = Some(now);
        state.locked |= state.timeout == AppLockTimeout::Immediate;
        self.publish(&state, now);
        if state.locked {
            return;
        }
        if let Some(timer) = state.timer.take() {
            timer.abort();
        }
        let timeout = state.timeout.span();
        drop(state);
        let Some(handle) = handle else { return };
        let link = self.clone();
        let timer = handle.spawn(async move {
            tokio::time::sleep(timeout).await;
            link.lock_if_due(epoch);
        });
        self.state().timer = Some(timer);
    }

    /// App 回到前台：宽限已经过去的当场锁上；还没过去的放行，宽限重新从下一次退到后台算。
    pub(crate) fn foregrounded(&self) {
        let now = Instant::now();
        let mut state = self.state();
        if !state.enabled {
            return;
        }
        state.epoch += 1;
        if let Some(timer) = state.timer.take() {
            timer.abort();
        }
        state.locked |= state.due(now);
        state.backgrounded_at = None;
        self.publish(&state, now);
    }

    /// 测试用：把退到后台的时刻往前挪 `elapsed`，再走到点判定，不真的等一分。没退过后台的先当成刚退。
    pub(crate) fn backdate_for_test(&self, elapsed: std::time::Duration) {
        let mut state = self.state();
        let at = state.backgrounded_at.unwrap_or_else(Instant::now);
        state.backgrounded_at = Some(at - elapsed);
        let epoch = state.epoch;
        drop(state);
        self.lock_if_due(epoch);
    }

    pub(super) fn lock_if_due(&self, epoch: u64) {
        let now = Instant::now();
        let mut state = self.state();
        if state.epoch != epoch || !state.due(now) {
            return;
        }
        state.locked = true;
        state.backgrounded_at = None;
        self.publish(&state, now);
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_writing(&self) -> MutexGuard<'_, ()> {
        self.0
            .writing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
