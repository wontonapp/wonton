use std::fs;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use wonton_l10n::l10n;
use wonton_protocol::{AppLockTimeout, AppLockViewModel};

use crate::l10n::{CATALOG, language};

pub(super) const SETTINGS_FILE: &str = "app-lock.json";

/// 设置文件的格式。宽限存枚举，不存裸秒数：加档位时旧文件照样读得懂。
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Settings {
    pub(super) enabled: bool,
    #[serde(default)]
    pub(super) timeout: AppLockTimeout,
}

pub(super) struct State {
    pub(super) enabled: bool,
    pub(super) timeout: AppLockTimeout,
    pub(super) locked: bool,
    /// 退到后台的时刻，宽限从这一刻起算；在前台时为空。
    pub(super) backgrounded_at: Option<Instant>,
    pub(super) problem: Option<String>,
    /// 每次前后台切换加一，定时器只在自己那一代还作数时动状态。
    pub(super) epoch: u64,
    /// 宽限到点的定时器。换作用域会连运行时一起停掉，所以靠 `epoch` 和时刻判定兜底。
    pub(super) timer: Option<JoinHandle<()>>,
}

impl State {
    pub(super) fn due(&self, now: Instant) -> bool {
        self.enabled
            && self
                .backgrounded_at
                .is_some_and(|at| now.duration_since(at) >= self.timeout.span())
    }

    /// 宽限到点的墙钟毫秒；没在等锁时是 `u64::MAX`。
    pub(super) fn deadline_ms(&self, now: Instant) -> u64 {
        let Some(at) = self.backgrounded_at else {
            return u64::MAX;
        };
        let remaining = self
            .timeout
            .span()
            .saturating_sub(now.saturating_duration_since(at));
        wall_ms().saturating_add(remaining.as_millis() as u64)
    }

    pub(super) fn view(&self, now: Instant) -> AppLockViewModel {
        AppLockViewModel {
            enabled: self.enabled,
            timeout: self.timeout,
            locked: self.locked || self.due(now),
            problem: self.problem.clone(),
        }
    }
}

pub(super) fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// 没设过时是 `None`。
pub(super) fn read_settings(path: &Path) -> Result<Option<Settings>, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(l10n!(
                CATALOG,
                language(),
                "app-lock-read-failed",
                path = path.display().to_string(),
                reason = error.to_string()
            ));
        }
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|error| {
        l10n!(
            CATALOG,
            language(),
            "app-lock-corrupt",
            path = path.display().to_string(),
            reason = error.to_string()
        )
    })
}
