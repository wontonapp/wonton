//! 建、订阅和取接口：页面状态通过 watch 送给壳，连不上时统一报未连接。

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::sync::watch::Sender as WatchSender;

use wonton_protocol::{FamilyProblem, FamilyViewModel, HomeStatus};

use crate::home::HomeLink;
use crate::plugins::PluginsLink;
use crate::plugins::api::CoreApi;
use crate::scope::reuse;

use super::FamilyLink;
use super::api;
use super::follow::follow_home;

impl FamilyLink {
    pub(crate) fn new(
        runtime: Handle,
        home: Arc<HomeLink>,
        plugins: Arc<PluginsLink>,
        view: Option<WatchSender<FamilyViewModel>>,
    ) -> Arc<Self> {
        let link = Arc::new(Self {
            runtime,
            home,
            plugins,
            view: reuse(view, FamilyViewModel::default()),
            live: AtomicBool::new(false),
            following: AtomicBool::new(false),
            queue: tokio::sync::Mutex::default(),
            epoch: AtomicU64::new(0),
        });
        link.ensure_following();
        link
    }

    pub(crate) fn sender(&self) -> WatchSender<FamilyViewModel> {
        self.view.clone()
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<FamilyViewModel> {
        self.view.subscribe()
    }

    pub(super) fn spawn(&self, future: impl Future<Output = ()> + Send + 'static) {
        self.runtime.spawn(future);
    }

    /// 没有跟随时钟就起一个；已经有在跑的就不重复起。
    pub(super) fn ensure_following(self: &Arc<Self>) {
        if self.following.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(self);
        self.runtime.spawn(async move { follow_home(weak).await });
    }

    pub(super) fn api(&self) -> Result<CoreApi, FamilyProblem> {
        self.plugins.api().map_err(|_| api::not_connected())
    }

    pub(super) fn available(&self) -> bool {
        !self.plugins.is_external()
            && self.home.view().status == HomeStatus::Connected
            && self.home.tunnel_outage().is_none()
    }
}
