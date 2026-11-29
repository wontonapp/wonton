use tokio::sync::watch;

use wonton_protocol::{
    AppLockViewModel, AppearanceViewModel, OnboardingViewModel, PagesViewModel, PluginsViewModel,
    SettingsViewModel, WidgetSnapshot,
};

use super::updates::Updates;

/// 插件页面的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct PluginsSubscription {
    updates: Updates<PluginsViewModel>,
}

impl PluginsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<PluginsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl PluginsSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<PluginsViewModel> {
        self.updates.next(PluginsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 底栏和插件页面的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct PagesSubscription {
    updates: Updates<PagesViewModel>,
}

impl PagesSubscription {
    pub(crate) fn new(receiver: watch::Receiver<PagesViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl PagesSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<PagesViewModel> {
        self.updates.next(PagesViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 新用户引导的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct OnboardingSubscription {
    updates: Updates<OnboardingViewModel>,
}

impl OnboardingSubscription {
    pub(crate) fn new(receiver: watch::Receiver<OnboardingViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl OnboardingSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<OnboardingViewModel> {
        self.updates.next(OnboardingViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// App 锁的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct AppLockSubscription {
    updates: Updates<AppLockViewModel>,
}

impl AppLockSubscription {
    pub(crate) fn new(receiver: watch::Receiver<AppLockViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl AppLockSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<AppLockViewModel> {
        self.updates.next(AppLockViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 外观的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct AppearanceSubscription {
    updates: Updates<AppearanceViewModel>,
}

impl AppearanceSubscription {
    pub(crate) fn new(receiver: watch::Receiver<AppearanceViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl AppearanceSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<AppearanceViewModel> {
        self.updates.next(AppearanceViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 设置首页的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct SettingsSubscription {
    updates: Updates<SettingsViewModel>,
}

impl SettingsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<SettingsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl SettingsSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<SettingsViewModel> {
        self.updates.next(SettingsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 系统入口快照的订阅（ADR-0100）：每写下一份快照来一次，壳据此让系统刷新小组件、更新快捷方式和搜索索引。
/// 用法同 [`SessionListSubscription`](super::SessionListSubscription)，只是这个核心启动后还没写过时，第一次 `next()` 等到写下第一份。
#[derive(uniffi::Object)]
pub struct WidgetSnapshotSubscription {
    updates: Updates<Option<WidgetSnapshot>>,
}

impl WidgetSnapshotSubscription {
    pub(crate) fn new(receiver: watch::Receiver<Option<WidgetSnapshot>>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl WidgetSnapshotSubscription {
    /// 等待下一份写下的快照。订阅取消或核心释放后返回 `None`。
    pub async fn next(&self) -> Option<WidgetSnapshot> {
        loop {
            if let Some(snapshot) = self.updates.next(Option::clone).await? {
                return Some(snapshot);
            }
        }
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}
