use tokio::sync::{Mutex, watch};

/// 订阅的共用部分：等 watch 通道的下一个值，可以取消。
pub(super) struct Updates<T> {
    receiver: Mutex<watch::Receiver<T>>,
    cancelled: watch::Sender<bool>,
}

impl<T> Updates<T> {
    pub(super) fn new(mut receiver: watch::Receiver<T>) -> Self {
        // 让第一次 next() 立即拿到当前值。
        receiver.mark_changed();
        Self {
            receiver: Mutex::new(receiver),
            cancelled: watch::Sender::new(false),
        }
    }

    pub(super) async fn next<R>(&self, view: impl FnOnce(&T) -> R) -> Option<R> {
        let mut cancelled = self.cancelled.subscribe();
        let mut receiver = self.receiver.lock().await;
        let changed = tokio::select! {
            biased;
            _ = cancelled.wait_for(|cancelled| *cancelled) => return None,
            changed = receiver.changed() => changed,
        };
        changed.ok()?;
        Some(view(&receiver.borrow_and_update()))
    }

    pub(super) fn cancel(&self) {
        self.cancelled.send_replace(true);
    }
}
