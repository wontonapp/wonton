//! 后台循环：看住升级器，启动时和之后每 6 小时查一次新版本。

use std::sync::Arc;
use std::time::Duration;

use super::Upgrades;

/// 多久看一次升级器和该不该查新版本。
const TICK: Duration = Duration::from_secs(10);

impl Upgrades {
    /// 后台：看住升级器，启动时和之后每 6 小时查一次新版本。
    pub fn spawn(self: &Arc<Self>) {
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                this.supervise().await;
                if this.check_due() {
                    this.trigger_check(false);
                }
                this.host.sleep(TICK).await;
            }
        });
    }
}
