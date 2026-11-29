use tokio::sync::watch;

use wonton_protocol::ChatViewModel;

use super::updates::Updates;

/// 未读总数来自聊天房间列表（邀请按 1 计），第一次立即返回；总数归零也会返回 0。
#[derive(uniffi::Object)]
pub struct UnreadSubscription {
    updates: Updates<ChatViewModel>,
}

impl UnreadSubscription {
    pub(crate) fn new(receiver: watch::Receiver<ChatViewModel>) -> Self {
        Self {
            updates: Updates::new(receiver),
        }
    }
}

#[uniffi::export]
impl UnreadSubscription {
    /// 等下一份房间列表的绝对总数；取消或核心释放后返回 None。
    pub async fn next(&self) -> Option<u32> {
        self.updates.next(crate::chat::unread_total).await
    }

    /// 取消订阅，同时结束正在等待的 next。
    pub fn cancel(&self) {
        self.updates.cancel();
    }
}

#[cfg(test)]
#[path = "unread_tests.rs"]
mod unread_tests;
