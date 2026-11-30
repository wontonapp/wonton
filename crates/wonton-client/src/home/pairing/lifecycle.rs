use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, PairingStage, PairingStatus};
use wonton_tunnel::pair::{self, PairingCode};

use super::super::HomeLink;
use super::state::{
    Abandoned, PAIR_BIND_ATTEMPTS, PAIR_BIND_TIMEOUT, PAIR_TICK, PAIR_WATCH_GRACE, PairingProgress,
};
use crate::l10n::{CATALOG, language};

impl HomeLink {
    pub(crate) fn pair(self: &Arc<Self>, code: PairingCode, device_name: &str) {
        let device_name = device_name.trim().to_owned();
        // 先换代再报“正在配对”：旧一次的看门线程和迟到的结果见到新的一代就不动状态。
        let attempt = self.pair_attempt.fetch_add(1, Ordering::SeqCst) + 1;
        let started = Instant::now();
        {
            let mut state = self
                .pairing_state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if self.pair_attempt.load(Ordering::SeqCst) != attempt {
                return;
            }
            state.progress = Some(PairingProgress {
                started,
                stage: PairingStage::Connecting,
            });
            state.text = None;
            state.language = None;
            self.view.send_modify(|view| {
                view.pairing = Some(PairingStatus::InProgress {
                    elapsed_ms: 0,
                    stage: PairingStage::Connecting,
                });
            });
        }
        let (limit, watchdog) = self.pair_deadlines();
        let (alive, ended) = mpsc::channel::<()>();
        let task = self
            .clone()
            .pair_with(code, device_name, language(), attempt, limit);
        let spawned = self.runtime.spawn(async move {
            let _alive = alive;
            task.await;
        });
        *self
            .pairing_task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(spawned);
        self.watch_pairing(attempt, watchdog, ended);
        self.tick_pairing(attempt);
    }
}

impl HomeLink {
    /// `CancelPairing`：放弃这次正在进行的配对，回到扫码或粘贴；没有正在进行的配对时返回 `InvalidInput`。
    /// 服务器可能已经按交出的码登记了这台设备，同一个码再配对仍能配上（服务端按设备幂等登记）。
    pub(crate) fn cancel_pairing(&self) -> Result<(), CoreError> {
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cancelled = self.view.send_if_modified(|view| {
            let in_progress = matches!(view.pairing, Some(PairingStatus::InProgress { .. }));
            if in_progress {
                // 先换代再清，和 pair() 同一招：pair_with 恰好在取消这一刻完成，见到新的一代就不动状态，
                // 不会把一次已经取消的配对的结果写回来。
                self.pair_attempt.fetch_add(1, Ordering::SeqCst);
                view.pairing = None;
            }
            in_progress
        });
        if !cancelled {
            return Err(CoreError::InvalidInput {
                reason: l10n!(CATALOG, language(), "home-pairing-not-pairing"),
            });
        }
        // 中止任务：被放弃的配对不该在后台继续连到自己的时限；迟到的看门线程和进度心跳不再认这一次。
        state.progress = None;
        state.text = None;
        state.language = None;
        drop(state);
        if let Some(task) = self
            .pairing_task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
        Ok(())
    }

    /// 进度心跳：正在配对时按秒把已等待的时间和到了哪一步反映进 ViewModel，壳按它决定何时补“还在连接”
    /// 和取消，不在壳里自己计时。换代、结束、取消都不再写；ViewModel 是唯一的落点，进度里只存事实。
    fn tick_pairing(self: &Arc<Self>, attempt: u64) {
        let home = Arc::downgrade(self);
        self.runtime.spawn(async move {
            let mut heartbeat = tokio::time::interval(PAIR_TICK);
            heartbeat.tick().await; // interval 的第一次是立即的，起配对时已经写过，跳过。
            while let Some(home) = home.upgrade() {
                heartbeat.tick().await;
                let snapshot = home
                    .pairing_state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .progress
                    .clone();
                let Some(progress) = snapshot else { break };
                let elapsed_ms =
                    u64::try_from(progress.started.elapsed().as_millis()).unwrap_or(u64::MAX);
                home.view.send_if_modified(|view| {
                    home.pair_attempt.load(Ordering::SeqCst) == attempt
                        && matches!(view.pairing, Some(PairingStatus::InProgress { .. }))
                        && {
                            view.pairing = Some(PairingStatus::InProgress {
                                elapsed_ms,
                                stage: progress.stage,
                            });
                            true
                        }
                });
                if home.pair_attempt.load(Ordering::SeqCst) != attempt {
                    break;
                }
            }
        });
    }

    /// 看门线程不在任何 tokio 运行时上：配对任务 panic、被停，或者运行时的线程被拖住、没了，状态照样变成失败，
    /// 不留一个转不完的圈（Android 上实测过作用域运行时的线程整个消失，没有任何停下的记录）。
    fn watch_pairing(
        self: &Arc<Self>,
        attempt: u64,
        deadline: Duration,
        ended: mpsc::Receiver<()>,
    ) {
        let home = Arc::downgrade(self);
        let watching = std::thread::Builder::new()
            .name("wonton-pair-watch".to_owned())
            .spawn(move || {
                // 发送端跟着配对任务的 future 走、从来不发：断开就是 future 没了（跑完、panic 或运行时停了）。
                let abandoned = match ended.recv_timeout(deadline) {
                    Err(mpsc::RecvTimeoutError::Timeout) => Abandoned::Timeout(deadline),
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => Abandoned::Ended,
                };
                if let Some(home) = home.upgrade() {
                    home.abandon_pairing(attempt, &abandoned);
                }
            });
        if let Err(error) = watching {
            tracing::error!(%error, "could not start the pairing watchdog");
        }
    }
}

impl HomeLink {
    /// 每小段的时限（见 [`pair::PAIR_TIMEOUT`]）和看门线程的时限：整次最多两次交换、每次四小段，加上两次绑定，
    /// 看门线程再多留一点，只兜“这几道时限都轮不到”的情况，不和它们抢着报。
    fn pair_deadlines(&self) -> (Duration, Duration) {
        #[cfg(feature = "test-hooks")]
        if let Some(deadlines) = *self
            .test_hooks
            .pair_deadlines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return deadlines;
        }
        (
            pair::PAIR_TIMEOUT,
            pair::PAIR_TIMEOUT * 8 + PAIR_BIND_TIMEOUT * PAIR_BIND_ATTEMPTS + PAIR_WATCH_GRACE,
        )
    }
}
