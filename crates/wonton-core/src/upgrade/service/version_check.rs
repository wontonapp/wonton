//! 触发和定时安排新版本检查。

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use wonton_protocol::CoreUpgradeCheck;

use super::super::check::channel;
use super::Upgrades;

/// 定时检查的间隔（已定 2）。
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 3600);

impl Upgrades {
    /// 在后台查一次新版本。已经在查、不跟渠道、有没结束的升级时什么都不做。
    pub fn trigger_check(self: &Arc<Self>, manual: bool) {
        if !self.may_check() || self.checking.swap(true, Ordering::SeqCst) {
            return;
        }
        // 复查期间保留上次的结果：确认页上的新版本不能闪一下没了。
        if matches!(self.current_check(), CoreUpgradeCheck::NotChecked) {
            self.set_check(CoreUpgradeCheck::Checking);
        }
        let this = self.clone();
        tokio::spawn(async move {
            this.check_now(manual).await;
            this.checking.store(false, Ordering::SeqCst);
        });
    }

    fn may_check(&self) -> bool {
        let follows = self.config.source.as_deref().and_then(channel).is_some();
        let idle = self
            .read_state(&self.owner_languages())
            .is_ok_and(|last| last.is_none_or(|s| s.is_ended()));
        self.config.is_installed() && follows && idle
    }

    pub(super) fn check_due(&self) -> bool {
        let now = self.host.now();
        let mut next = self.next_check.lock().expect("升级检查的锁中毒");
        if now < *next || !self.may_check() {
            return false;
        }
        *next = now + CHECK_INTERVAL.as_secs();
        true
    }
}
