use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tokio::runtime::Handle;
use tokio::sync::watch::Sender as WatchSender;
use wonton_protocol::ClientsDomainViewModel;

use super::super::api;
use super::ClientsDomainLink;
use super::helpers::lock;
use crate::home::HomeLink;
use crate::scope::reuse;

/// 设置页可以依赖这一项，空 ViewModel 的 `Loading` 够用；页面开着时第一次取设置由 `RefreshDomain` 发起。
impl ClientsDomainLink {
    pub(crate) fn new(
        handle: Handle,
        home: Arc<HomeLink>,
        view: Option<WatchSender<ClientsDomainViewModel>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            handle,
            home,
            view: reuse(view, ClientsDomainViewModel::default()),
            languages: Mutex::new(Vec::new()),
            client: Mutex::new(None),
            queue: tokio::sync::Mutex::new(()),
            saved_provider: Mutex::new(None),
            fetched: AtomicBool::new(false),
            served: Mutex::new(None),
        })
    }

    pub(crate) fn sender(&self) -> WatchSender<ClientsDomainViewModel> {
        self.view.clone()
    }

    /// 壳告诉核心 App 的语言；取到过设置就重取，证书和 CAA 的说明跟着换语言。
    pub(crate) fn set_languages(self: &Arc<Self>, languages: Vec<String>) {
        {
            let mut current = lock(&self.languages);
            if *current == languages {
                return;
            }
            *current = languages;
        }
        if self.fetched.load(Ordering::SeqCst) {
            self.refresh();
        }
    }

    pub(super) fn api(&self) -> Result<api::Api, api::Failure> {
        // 已知隧道不通就立刻失败，不等超时。
        if let Some(reason) = self.home.tunnel_outage() {
            return Err(api::Failure::transport(reason));
        }
        let proxy = self.home.view().proxy.ok_or_else(not_connected)?;
        let base = self.home.core_url().ok_or_else(not_connected)?;
        let client = {
            let mut cached = lock(&self.client);
            match cached.as_ref() {
                Some((settings, client)) if *settings == proxy => client.clone(),
                _ => {
                    let client = api::proxied_client(&proxy)?;
                    *cached = Some((proxy.clone(), client.clone()));
                    client
                }
            }
        };
        Ok(api::Api::new(base, client, lock(&self.languages).clone()))
    }

    pub(super) fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        self.handle.spawn(task);
    }
}

fn not_connected() -> api::Failure {
    api::Failure::not_connected()
}
