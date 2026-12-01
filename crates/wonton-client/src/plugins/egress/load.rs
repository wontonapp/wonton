//! 取设置页的状态：探测还没完就接着取，最多跟随几次。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{EgressProxySettings, PluginProblem};

use super::super::api::READ_TIMEOUT;
use super::super::{POLL_INTERVAL, PluginsLink};
use super::PATH;
use super::probe::probe_settled;
use super::view::current_of;

/// 取到旧结果时最多再取这么多次。App 和服务器的时钟对不上时，结果永远显得旧，不能一直取下去。
const FOLLOW_UPS: usize = 8;

impl PluginsLink {
    /// `RefreshEgressProxy`：主人打开设置页。正在保存时等保存的结果。
    pub(crate) fn refresh_egress(self: &Arc<Self>) {
        if self.view.borrow().egress.saving {
            return;
        }
        self.view
            .send_modify(|view| view.egress.save_problem = None);
        self.follow_egress();
    }

    pub(super) fn follow_egress(self: &Arc<Self>) {
        let generation = self.generation.load(Ordering::SeqCst);
        let epoch = self.egress_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        self.view.send_modify(|view| view.egress.loading = true);
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            for attempt in 0..=FOLLOW_UPS {
                if attempt > 0 {
                    tokio::time::sleep(POLL_INTERVAL).await;
                }
                let fetched = link.fetch_egress().await;
                if link.egress_epoch.load(Ordering::SeqCst) != epoch || !link.is_current(generation)
                {
                    return;
                }
                let settled = fetched.as_ref().map_or(true, probe_settled);
                link.view.send_modify(|view| {
                    view.egress.loading = false;
                    match fetched {
                        Ok(settings) => {
                            view.egress.current = Some(current_of(settings));
                            view.egress.load_problem = None;
                        }
                        Err(problem) => view.egress.load_problem = Some(problem),
                    }
                });
                if settled {
                    return;
                }
            }
        });
    }

    async fn fetch_egress(&self) -> Result<EgressProxySettings, PluginProblem> {
        self.api()?.get(&PATH, &[], READ_TIMEOUT).await
    }
}
