use tokio::sync::watch;

use wonton_protocol::{
    BotContactsViewModel, ChatViewModel, ComposerViewModel, ConfirmationsViewModel,
    TransfersViewModel,
};

use super::updates::Updates;

/// 聊天状态的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct ChatSubscription {
    updates: Updates<ChatViewModel>,
}

impl ChatSubscription {
    pub(crate) fn new(receiver: watch::Receiver<ChatViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl ChatSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<ChatViewModel> {
        self.updates.next(ChatViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// “等你确认”列表的订阅（ADR-0016），用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct ConfirmationsSubscription {
    updates: Updates<ConfirmationsViewModel>,
}

impl ConfirmationsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<ConfirmationsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl ConfirmationsSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<ConfirmationsViewModel> {
        self.updates.next(ConfirmationsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 传输列表的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct TransfersSubscription {
    updates: Updates<TransfersViewModel>,
}

impl TransfersSubscription {
    pub(crate) fn new(receiver: watch::Receiver<TransfersViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl TransfersSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<TransfersViewModel> {
        self.updates.next(TransfersViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// Bot 联系人页（ADR-0045、ADR-0050）的订阅，用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct BotContactsSubscription {
    updates: Updates<BotContactsViewModel>,
}

impl BotContactsSubscription {
    pub(crate) fn new(receiver: watch::Receiver<BotContactsViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl BotContactsSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<BotContactsViewModel> {
        self.updates.next(BotContactsViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

/// 一个房间输入框的订阅（ADR-0094），用法同 [`SessionListSubscription`](super::SessionListSubscription)。
#[derive(uniffi::Object)]
pub struct ComposerSubscription {
    updates: Updates<ComposerViewModel>,
}

impl ComposerSubscription {
    pub(crate) fn new(receiver: watch::Receiver<ComposerViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl ComposerSubscription {
    /// 等待下一份 ViewModel，语义同 [`SessionListSubscription::next`](super::SessionListSubscription::next)。
    pub async fn next(&self) -> Option<ComposerViewModel> {
        self.updates.next(ComposerViewModel::clone).await
    }

    /// 取消订阅，语义同 [`SessionListSubscription::cancel`](super::SessionListSubscription::cancel)。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}
