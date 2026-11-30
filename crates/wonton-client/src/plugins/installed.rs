//! 取已安装列表和磁盘空间放进 ViewModel：按发起顺序取舍，晚到的旧响应丢掉。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{HomeStatus, InstalledPlugins, PluginFailure, PluginProblem, StorageUsage};

use super::api::{CoreApi, READ_TIMEOUT};
use super::{PluginsLink, cache, identity, lock};

impl PluginsLink {
    /// 取磁盘空间放进 ViewModel。连不上不算它的问题：主屏的连接那一行已经说了。
    pub(super) fn spawn_storage(self: &Arc<Self>) {
        let generation = self.generation.load(Ordering::SeqCst);
        let link = Arc::clone(self);
        self.runtime.spawn(async move {
            let fetched: Result<StorageUsage, PluginProblem> = match link.api() {
                Ok(api) => api.get(&["storage"], &[], READ_TIMEOUT).await,
                Err(problem) => Err(problem),
            };
            if !link.is_current(generation) {
                return;
            }
            link.view.send_modify(|view| match fetched {
                Ok(usage) => {
                    view.storage = Some(usage);
                    view.storage_problem = None;
                }
                Err(problem) => {
                    view.storage = None;
                    view.storage_problem =
                        (problem.reason != PluginFailure::TransportUnavailable).then_some(problem);
                }
            });
        });
    }

    /// 取已安装列表放进 ViewModel，有插件正在变化时开始盯着。其间换了服务器时，成败都不算数。
    pub(super) async fn fetch_installed(self: &Arc<Self>) -> Result<(), PluginProblem> {
        let generation = self.generation.load(Ordering::SeqCst);
        let server = self.home.view().server_id;
        let api = self.api()?;
        self.fetch_installed_from(&api, generation, &server).await
    }

    pub(super) async fn fetch_installed_from(
        self: &Arc<Self>,
        api: &CoreApi,
        generation: u64,
        server: &Option<String>,
    ) -> Result<(), PluginProblem> {
        // 序号从 1 开始：0 会和 applied_seq 的初值撞车，第一个响应会被当成旧的丢掉。
        let seq = self.fetch_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let result: Result<InstalledPlugins, PluginProblem> = api
            .get(&["plugins"], &[], READ_TIMEOUT)
            .await
            .map(identity::list);
        if !self.is_current_home(generation, server)
            || self.home.view().status != HomeStatus::Connected
        {
            return Ok(());
        }
        let installed = result?;
        // 晚到的旧响应直接丢掉：内容是发起时家里服务器的状态，不能盖住已应用的新状态。
        if seq <= self.applied_seq.load(Ordering::SeqCst) {
            return Ok(());
        }
        if self.view.borrow().installed.as_ref() != Some(&installed)
            && let Some(server) = server
        {
            cache::save(&self.installed_cache, server.clone(), installed.clone()).await;
        }
        if !self.is_current_home(generation, server)
            || self.home.view().status != HomeStatus::Connected
        {
            return Ok(());
        }
        self.applied_seq.store(seq, Ordering::SeqCst);
        let mut installed_server = lock(&self.installed_server);
        *installed_server = server.clone();
        self.view.send_modify(|view| {
            view.installed = Some(installed);
            Self::derive(view);
        });
        drop(installed_server);
        if self.needs_polling().is_some() {
            self.start_polling();
        }
        Ok(())
    }

    pub(super) async fn list_installed(&self) -> Result<InstalledPlugins, PluginProblem> {
        self.api()?
            .get(&["plugins"], &[], READ_TIMEOUT)
            .await
            .map(identity::list)
    }
}
