//! 跟着家里的连接：语言、前台、隧道状态和换服务器时忘掉上一台的东西。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{CoreUpgradeViewModel, EgressViewModel, HomeStatus, StoreLoadState};

use super::{PluginsLink, cache, lock, tasks};

impl PluginsLink {
    /// 壳告诉核心系统的语言偏好。已经取到的列表是按旧语言挑的，换了语言就重新取。
    pub(crate) fn set_languages(self: &Arc<Self>, languages: Vec<String>) {
        {
            let mut current = lock(&self.languages);
            if *current == languages {
                return;
            }
            *current = languages;
        }
        self.forget_owner_secrets();
        let (installed, store) = {
            let view = self.view.borrow();
            (view.installed.is_some(), view.store.is_some())
        };
        if installed {
            self.refresh_installed();
        }
        if store {
            self.refresh_store(false);
        }
    }

    pub(crate) fn foregrounded(self: &Arc<Self>) {
        if self.external {
            return;
        }
        self.foreground.store(true, Ordering::SeqCst);
        self.ports.set_foreground(true);
        self.poll_changed.notify_one();
        self.refresh_installed();
        self.fetch_core_upgrade();
    }

    /// 隧道正在建：这时不用发请求，连上后 [`follow_home`](super::support::follow_home) 接着取。
    pub(super) fn connecting(&self) -> bool {
        self.home.view().status == HomeStatus::Connecting
    }

    /// 配对到了另一台服务器：上一台的列表不能再显示；做完的任务不留，进行中的等不到结果了。还想看商店的话接着取，商店页可能
    /// 正开着。
    pub(super) fn forget_server(&self) {
        let _registry = lock(&self.registry);
        let mut store_request = lock(&self.store_request);
        store_request.revision += 1;
        store_request.force = false;
        self.generation.fetch_add(1, Ordering::SeqCst);
        lock(&self.starts).clear();
        self.forget_owner_secrets();
        cache::forget(&self.installed_cache);
        let mut installed_server = lock(&self.installed_server);
        *installed_server = None;
        self.view.send_modify(|view| {
            *lock(&self.problem_of) = None;
            view.installed = None;
            view.store = None;
            view.store_load = StoreLoadState::NotRequested;
            view.problem = None;
            view.starts.clear();
            view.update_batch = None;
            view.egress = EgressViewModel::default();
            view.registry_mirror = wonton_protocol::RegistryMirrorViewModel::default();
            view.core_upgrade = CoreUpgradeViewModel::default();
            view.storage = None;
            view.storage_problem = None;
            view.tasks.retain(|task| task.state.in_progress());
            for task in &mut view.tasks {
                task.state = tasks::server_changed();
                task.waiting_for_connection = false;
            }
            Self::derive(view);
        });
        drop(installed_server);
        drop(store_request);
        self.forget_core_upgrade();
        self.forget_takeover();
    }

    /// 连不上时不知道现在还剩多少，不留着上次的数字。
    pub(super) fn forget_storage(&self) {
        self.view.send_if_modified(|view| {
            let changed = view.storage.is_some() || view.storage_problem.is_some();
            view.storage = None;
            view.storage_problem = None;
            changed
        });
    }

    pub(super) fn is_current_home(&self, generation: u64, server: &Option<String>) -> bool {
        self.is_current(generation) && self.home.view().server_id == *server
    }

    pub(super) fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }
}
