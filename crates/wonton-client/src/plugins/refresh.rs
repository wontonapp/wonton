//! 重新取已安装列表的发起和收尾：忙碌计数、哪次请求留下问题、成败按发起时的服务器算。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{PluginFailure, PluginProblem};

use super::{Listing, PluginsLink, lock};

impl PluginsLink {
    /// `RefreshPlugins`：在后台重新取已安装的插件。隧道断着时请求会触发重连，所以只在主人要看的时候发，隧道状态变化时不发。
    pub(crate) fn refresh_installed(self: &Arc<Self>) {
        if self.external || self.connecting() {
            return;
        }
        let link = self.clone();
        self.runtime.spawn(async move {
            link.home.retry_if_rejected().await;
            link.spawn_installed();
            link.spawn_storage();
        });
    }

    pub(super) fn spawn_installed(self: &Arc<Self>) {
        let link = self.clone();
        let generation = self.generation.load(Ordering::SeqCst);
        self.begin_refresh();
        self.runtime.spawn(async move {
            let result = link.fetch_installed().await;
            link.end_refresh(Listing::Installed, generation, result);
        });
    }

    pub(super) fn begin_refresh(&self) {
        let mut in_flight = lock(&self.in_flight);
        *in_flight += 1;
        self.view.send_if_modified(|view| {
            let changed = !view.refreshing;
            view.refreshing = true;
            changed
        });
    }

    pub(super) fn finish_refresh(&self) {
        let mut in_flight = lock(&self.in_flight);
        *in_flight -= 1;
        if *in_flight == 0 {
            self.view.send_modify(|view| view.refreshing = false);
        }
    }

    /// 其间换了服务器时，成败都不算数，不能清掉新服务器的问题。
    pub(super) fn end_refresh(
        &self,
        listing: Listing,
        generation: u64,
        result: Result<(), PluginProblem>,
    ) {
        if self.is_current(generation) {
            self.record(listing, result);
        }
        self.finish_refresh();
    }

    /// 已安装列表连不上由 `HomeViewModel::notice` 负责说，连上后 [`follow_home`](super::support::follow_home) 再取；
    /// 启动失败必须明确显示。成功只清同一个来源的问题，避免另一插件的启动成功覆盖失败。
    pub(super) fn record(&self, listing: Listing, result: Result<(), PluginProblem>) {
        self.view.send_if_modified(|view| {
            let mut source = lock(&self.problem_of);
            match result {
                Err(problem)
                    if !matches!(listing, Listing::Start(_))
                        && problem.reason == PluginFailure::TransportUnavailable =>
                {
                    false
                }
                Ok(()) => {
                    let clears = view.problem.is_some() && source.as_ref() == Some(&listing);
                    if clears {
                        view.problem = None;
                        *source = None;
                    }
                    clears
                }
                Err(problem) => {
                    view.problem = Some(problem);
                    *source = Some(listing);
                    true
                }
            }
        });
    }
}
