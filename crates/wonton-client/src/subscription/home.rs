use tokio::sync::watch;

use wonton_protocol::{
    ClientsDomainViewModel, FamilyViewModel, FriendsViewModel, HomeViewModel, PeersViewModel,
    ServersViewModel,
};

use super::updates::Updates;

/// 家里服务器连接的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct HomeSubscription {
    updates: Updates<HomeViewModel>,
}

impl HomeSubscription {
    pub(crate) fn new(receiver: watch::Receiver<HomeViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl HomeSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<HomeViewModel> {
        self.updates.next(HomeViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 配过的服务器列表的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct ServersSubscription {
    updates: Updates<ServersViewModel>,
}

impl ServersSubscription {
    pub(crate) fn new(receiver: watch::Receiver<ServersViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl ServersSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<ServersViewModel> {
        self.updates.next(ServersViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// “其他服务器”页面（ADR-0050）的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct PeersSubscription {
    updates: Updates<PeersViewModel>,
}

impl PeersSubscription {
    pub(crate) fn new(receiver: watch::Receiver<PeersViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl PeersSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<PeersViewModel> {
        self.updates.next(PeersViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 好友页（ADR-0051）的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct FriendsSubscription {
    updates: Updates<FriendsViewModel>,
}

impl FriendsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<FriendsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl FriendsSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<FriendsViewModel> {
        self.updates.next(FriendsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 成员页（ADR-0088）的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct FamilySubscription {
    updates: Updates<FamilyViewModel>,
}

impl FamilySubscription {
    pub(crate) fn new(receiver: watch::Receiver<FamilyViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl FamilySubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<FamilyViewModel> {
        self.updates.next(FamilyViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// “HTTPS 和域名”设置页（ADR-0089）的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct ClientsDomainSubscription {
    updates: Updates<ClientsDomainViewModel>,
}

impl ClientsDomainSubscription {
    pub(crate) fn new(receiver: watch::Receiver<ClientsDomainViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl ClientsDomainSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<ClientsDomainViewModel> {
        self.updates.next(ClientsDomainViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}
