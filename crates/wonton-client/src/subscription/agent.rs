use tokio::sync::watch;

use wonton_protocol::{AgentChainsViewModel, AgentModelsViewModel};

use super::updates::Updates;

/// Agent 链列表的订阅（ADR-0061 第 10 节），用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct AgentChainsSubscription {
    updates: Updates<AgentChainsViewModel>,
}

impl AgentChainsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<AgentChainsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl AgentChainsSubscription {
    /// 等待下一份链列表，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<AgentChainsViewModel> {
        self.updates.next(AgentChainsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 一个 Bot 的模型页（ADR-0129）的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct AgentModelsSubscription {
    updates: Updates<AgentModelsViewModel>,
}

impl AgentModelsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<AgentModelsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl AgentModelsSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<AgentModelsViewModel> {
        self.updates.next(AgentModelsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}
