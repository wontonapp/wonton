use std::sync::Arc;
use std::sync::atomic::Ordering;

use reqwest::Method;

use super::super::{POLL_INTERVAL, PluginsLink, lock};
use super::call::PATH;
use super::local::now_ms;

impl PluginsLink {
    /// 只有一个在跑。退出时再发布一次：刚过时限时，要从“暂时连不上”变成“不确定”。
    pub(super) fn follow_core_upgrade(self: &Arc<Self>) {
        if self.upgrade_polling_paused.load(Ordering::SeqCst) {
            return;
        }
        {
            let mut local = lock(&self.upgrade);
            if local.polling || !local.live(now_ms()) {
                return;
            }
            local.polling = true;
        }
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            loop {
                tokio::time::sleep(POLL_INTERVAL).await;
                let epoch = {
                    let mut local = lock(&link.upgrade);
                    if link.upgrade_polling_paused.load(Ordering::SeqCst) || !local.live(now_ms()) {
                        local.polling = false;
                        break;
                    }
                    if local.requesting {
                        continue;
                    }
                    local.follow_ups = local.follow_ups.saturating_sub(1);
                    local.epoch
                };
                let fetched = link.upgrade_call(Method::GET, &PATH, None).await;
                link.settle_core_upgrade(epoch, fetched);
            }
            link.publish_core_upgrade();
        });
    }

    /// 隧道连上或回到前台：只看状态，不查新版本。
    pub(crate) fn fetch_core_upgrade(self: &Arc<Self>) {
        if self.connecting() {
            return;
        }
        let epoch = lock(&self.upgrade).epoch;
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            let fetched = link.upgrade_call(Method::GET, &PATH, None).await;
            link.settle_core_upgrade(epoch, fetched);
        });
    }

    /// 关掉升级状态的定时轮询，已经开着的循环到下一次醒来为止。只有测试用。
    pub(crate) fn stop_upgrade_polling(&self) {
        self.upgrade_polling_paused.store(true, Ordering::SeqCst);
    }
}
