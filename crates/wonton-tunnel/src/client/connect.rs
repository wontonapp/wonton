//! 建连与重连：最多一次建连、退避、拨号时限，以及连接断开后的状态补记。

use std::{
    fmt,
    sync::{
        Arc, Weak,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use iroh::endpoint::{Connection, ConnectionError};
use tracing::info;

use super::{
    Attempt, CLOSE_NORMAL, Inner, TunnelClient, TunnelError, TunnelStatus, lock,
    path::without_fake_ips, suspend,
};
use crate::error::{from_connect_error, from_connection_error};

/// 一次建连最长这么久。n0 中继冷启动的 P90 约 5.5 秒（ADR-0004）；不设时要等 QUIC 的 30 秒超时，网络恢复时
/// 还卡在这次注定失败的握手上（ADR-0032 的改前实测：恢复后 32 秒才连上）。
///
/// 冷启动的慢设备上一次握手要更久（翻译层、冷缓存），首批建连由调用方用
/// [`TunnelClient::set_dial_deadline`] 放宽；之后的建连还是这个值，服务器真没了照样 12 秒就放弃。
pub const DIAL_DEADLINE: Duration = Duration::from_secs(12);
/// 请求等连接最长这么久，然后失败。比 [`DIAL_DEADLINE`] 长：刚发起的建连能等到真实结果。
pub(crate) const HOLD_DEADLINE: Duration = Duration::from_secs(15);

/// 建连时限。默认宽窄都是 [`DIAL_DEADLINE`]，冷启动由调用方另设。
#[derive(Debug)]
pub(super) struct DialTiming {
    /// 调用方手里还剩几次冷启动的建连，每次建连用掉一次。同一次建连可以拨好几次（断了重拨），
    /// 名额跨客户端共享，客户端换掉也不作废。
    pub(super) allowance: Arc<AtomicU32>,
    pub(super) cold: Duration,
    pub(super) warm: Duration,
}

impl Default for DialTiming {
    fn default() -> Self {
        Self {
            allowance: Arc::new(AtomicU32::new(0)),
            cold: DIAL_DEADLINE,
            warm: DIAL_DEADLINE,
        }
    }
}

impl DialTiming {
    /// 这一次建连等多久。冷启动的名额由 [`take`] 扣，扣完用 `warm`。
    fn next(&self) -> Duration {
        if take(&self.allowance) {
            return self.cold;
        }
        self.warm
    }

    /// 已经连上过：剩下的名额作废。名额只给这一轮第一次连上之前的拨号，之后断了重拨按正常的时限。
    fn connected(&self) {
        self.allowance.store(0, Ordering::SeqCst);
    }
}

/// 名额还有就扣掉一个并返回真。
fn take(allowance: &AtomicU32) -> bool {
    let mut remaining = allowance.load(Ordering::SeqCst);
    while remaining > 0 {
        match allowance.compare_exchange_weak(
            remaining,
            remaining - 1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => return true,
            Err(actual) => remaining = actual,
        }
    }
    false
}

impl TunnelClient {
    /// 别等了，马上重试：清零退避，取消正在进行的建连。回到前台、网络变化、主人点“重试”时调用。
    ///
    /// 换网之后，旧网络上的握手已经没有意义，它的重传间隔也退避到了几秒。现有连接不动，要不要换由
    /// [`probe`](Self::probe) 确认：iroh 可能正在把它迁移到新路径上。
    pub fn retry_now(&self) {
        lock(&self.inner.pacing).reset();
        let mut current = lock(&self.inner.attempt);
        let replaceable = current
            .as_ref()
            .is_some_and(|attempt| match attempt.outcome() {
                None => attempt.cancellable,
                Some(Ok(conn)) => was_rejected(&conn),
                Some(Err(err)) => err == TunnelError::Unauthorized,
            });
        if replaceable && let Some(attempt) = current.take() {
            attempt.task.abort();
        }
    }

    /// 取一条可用连接：复用现有连接；没有或已断开时等下一次建连，最多等 [`HOLD_DEADLINE`]。
    pub(super) async fn connection(&self) -> Result<Connection, TunnelError> {
        match tokio::time::timeout(HOLD_DEADLINE, self.wait_for_connection()).await {
            Ok(result) => result,
            Err(_) => Err(self
                .stats()
                .last_failure
                .unwrap_or_else(|| TunnelError::transport("连接限时内没有建好"))),
        }
    }

    async fn wait_for_connection(&self) -> Result<Connection, TunnelError> {
        loop {
            if self.inner.closed.load(Ordering::SeqCst) {
                return Err(TunnelError::Closed);
            }
            let attempt = self.inner.usable_attempt();
            // 被 `retry_now` 取消了：取新的那次。
            let Some(result) = attempt.finished().await else {
                continue;
            };
            let conn = result?;
            return match conn.close_reason() {
                None => Ok(conn),
                // 刚建好就被关闭。被服务端拒绝时，下一次调用也是这个结果；其他原因下一次调用会重新建连。
                Some(reason) => Err(from_connection_error(&reason)),
            };
        }
    }
}

impl Inner {
    /// 返回进行中或可用的建连尝试；没有、上一次已经失败或连接已断开时开始新的一次。
    pub(super) fn usable_attempt(self: &Arc<Self>) -> Arc<Attempt> {
        let mut current = lock(&self.attempt);
        if let Some(attempt) = current.as_ref() {
            let stale = match attempt.outcome() {
                None => false,
                // 服务端不认这台设备时，重拨只会再被拒一次，状态还会在“连接中”和“要配对”之间跳。等 `retry_now`。
                Some(Ok(conn)) => conn.close_reason().is_some() && !was_rejected(&conn),
                Some(Err(TunnelError::Unauthorized)) => false,
                Some(Err(_)) => !attempt.recently_revalidated(suspend::now(self.clock.as_deref())),
            };
            if !stale {
                return attempt.clone();
            }
            // 连接已经被对端关掉、`watch_close` 还没轮到写状态时，先如实写断开再重拨。不写的话状态从“已连接”
            // 直接跳到新一次建连的“连接中”，旧连接的关闭事件到时已不是当前连接、不再写：断开次数少记一次，
            // 核心也不知道这条连接是断了（实测请求恰好在关闭后立刻到达时，连不上的闸门放过了它，白等一次建连）。
            // 本机关掉的连接由关的地方写。
            if let Some(Ok(conn)) = attempt.outcome()
                && let Some(reason) = conn.close_reason()
                && !matches!(reason, ConnectionError::LocallyClosed)
            {
                self.set_status(TunnelStatus::Disconnected(from_connection_error(&reason)));
            }
        }
        let attempt = Attempt::spawn(true, false, self, self.clone().dial());
        *current = Some(attempt.clone());
        attempt
    }

    pub(super) fn live_connection(&self) -> Option<Connection> {
        let attempt = lock(&self.attempt).clone()?;
        match attempt.outcome() {
            Some(Ok(conn)) if conn.close_reason().is_none() => Some(conn),
            _ => None,
        }
    }

    /// 等到退避结束，建一次连接。
    pub(super) async fn dial(self: Arc<Self>) -> Result<Connection, TunnelError> {
        let not_before = lock(&self.pacing).not_before();
        if let Some(not_before) = not_before {
            tokio::time::sleep_until(not_before).await;
        }
        self.set_status(TunnelStatus::Connecting);
        let server_addr = without_fake_ips(lock(&self.server).clone());
        let server = server_addr.id.fmt_short();
        let started = Instant::now();
        let deadline = lock(&self.dial).next();
        let dialed =
            tokio::time::timeout(deadline, self.endpoint.connect(server_addr, self.alpn)).await;
        let conn = match dialed {
            Ok(Ok(conn)) => conn,
            Ok(Err(err)) => {
                let err = from_connect_error(&err);
                return Err(self.dial_failed(err, &server, deadline));
            }
            Err(_) => {
                let err = TunnelError::transport("建连限时内没有回应");
                return Err(self.dial_failed(err, &server, deadline));
            }
        };
        lock(&self.dial).connected();
        if self.closed.load(Ordering::SeqCst) {
            conn.close(CLOSE_NORMAL, b"client closed");
            return Err(TunnelError::Closed);
        }
        let handshake = started.elapsed();
        lock(&self.stats).handshake = Some(handshake);
        let handshake_ms = handshake.as_millis();
        info!(%server, handshake_ms, "隧道连接已建立");
        watch_close(Arc::downgrade(&self), &conn);
        Ok(conn)
    }

    /// 记下这次失败。`deadline` 也记日志：查日志时看得出是哪个时限掐的（冷启动和正常的不一样）。
    fn dial_failed(
        &self,
        err: TunnelError,
        server: &impl fmt::Display,
        deadline: Duration,
    ) -> TunnelError {
        info!(%server, ?deadline, code = err.code(), "隧道建连失败");
        lock(&self.pacing).failed();
        let mut stats = lock(&self.stats);
        stats.failed_dials = stats.failed_dials.saturating_add(1);
        drop(stats);
        self.set_status(TunnelStatus::Disconnected(err.clone()));
        err
    }
}

pub(crate) fn was_rejected(conn: &Connection) -> bool {
    conn.close_reason()
        .is_some_and(|reason| matches!(from_connection_error(&reason), TunnelError::Unauthorized))
}

/// 监听连接关闭，把断开原因写进状态。只持有弱引用，不会让连接或客户端多活。
fn watch_close(inner: Weak<Inner>, conn: &Connection) {
    let closed = conn.weak_handle().closed();
    let conn_id = conn.stable_id();
    tokio::spawn(async move {
        let Some(closed) = closed.await else {
            tracing::debug!(conn_id, "watch_close: closed without a reason");
            return;
        };
        let Some(inner) = inner.upgrade() else {
            return;
        };
        // 本机断开的连接，断开的地方已经写了状态和原因。
        if matches!(closed.reason, ConnectionError::LocallyClosed) {
            return;
        }
        let err = from_connection_error(&closed.reason);
        tracing::debug!(conn_id, code = err.code(), "watch_close: connection closed");
        let server = lock(&inner.server).id.fmt_short();
        info!(%server, code = err.code(), "隧道连接已断开");
        let confirmed = *lock(&inner.confirmed) == Some(conn_id);
        if !confirmed {
            lock(&inner.pacing).failed();
        }
        inner.mark(conn_id, TunnelStatus::Disconnected(err));
    });
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod connect_tests;
