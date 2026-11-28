//! 客户端状态与统计：状态变化、指标快照和当前路径都从这里读。

use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime},
};

use iroh::endpoint::{Connection, ConnectionError, PathEventStream};
use tokio::sync::watch;

use super::{Inner, PathInfo, PathKind, TunnelClient, TunnelStreamStats};
use crate::error::{TunnelError, from_connection_error};

/// 隧道客户端的连接状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelStatus {
    /// 还没有连接过。第一次使用时自动连接。
    Idle,
    /// 正在建立连接，或者连接已建立但服务端还没确认本设备的授权。
    Connecting,
    /// 连接可用，服务端已确认授权。
    Connected,
    /// 连接失败或已断开，原因见错误；下一次使用时自动重连。
    Disconnected(TunnelError),
    /// 客户端已关闭，不再重连。
    Closed,
}

/// 连接质量的指标，给连接页和日志用。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TunnelStats {
    /// 最近一次建连的耗时。
    pub handshake: Option<Duration>,
    /// 最后一次确认服务端有回应的时间。
    pub last_confirmed: Option<SystemTime>,
    /// 连接从可用变成不可用的次数。
    pub disconnects: u32,
    /// 当前连接发出的 QUIC 包数。
    pub sent_packets: u64,
    /// 当前连接收到的 QUIC 包数：判活用确认帧，这只是给日志和测试用的。
    pub received_packets: u64,
    /// 当前连接判定丢失的 QUIC 包数。
    pub lost_packets: u64,
    /// 距上次确认连上，建连已经失败的次数，连上就清零：判断“这一轮是不是已经失败过”用。给人看的
    /// 失败原因在 [`Self::last_failure`]，那边连上之后还留着。
    pub failed_dials: u32,
    /// 最近一次失败的原因。连上之后还留着，方便查刚才的问题。
    pub last_failure: Option<TunnelError>,
    /// 一直走中继、为了让直连再试而主动断开重拨的次数（[`TunnelClient::redial_if_stuck_on_relay`]）。
    pub relay_redials: u32,
    /// 客户端开着的隧道流。
    pub streams: TunnelStreamStats,
}

impl fmt::Display for TunnelStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => f.write_str("未连接"),
            Self::Connecting => f.write_str("连接中"),
            Self::Connected => f.write_str("已连接"),
            Self::Disconnected(err) => write!(f, "已断开：{err}"),
            Self::Closed => f.write_str("已关闭"),
        }
    }
}

impl TunnelClient {
    /// 当前状态。
    pub fn status(&self) -> TunnelStatus {
        self.inner.status.borrow().clone()
    }

    /// 订阅状态变化。watch 只保留最新状态，订阅方处理慢也不会积压事件。
    pub fn watch_status(&self) -> watch::Receiver<TunnelStatus> {
        self.inner.status.subscribe()
    }

    /// 连接质量的指标。
    pub fn stats(&self) -> TunnelStats {
        let mut stats = lock(&self.inner.stats).clone();
        stats.streams = self.inner.streams.snapshot();
        stats.relay_redials = lock(&self.inner.sticky).total_redials();
        if let Some(conn) = self.inner.live_connection() {
            let current = conn.stats();
            stats.sent_packets = current.sent_packets;
            stats.lost_packets = current.lost_packets;
            stats.received_packets = current.udp_rx.datagrams;
        }
        stats
    }

    /// 当前连接正在使用的传输路径。没有可用连接时返回 `None`。
    pub fn path(&self) -> Option<PathInfo> {
        let conn = self.inner.live_connection()?;
        let paths = conn.paths();
        let selected = paths.iter().find(|path| path.is_selected())?;
        let kind = if selected.is_relay() {
            PathKind::Relay
        } else {
            PathKind::Direct
        };
        let stats = selected.stats();
        Some(PathInfo {
            connection_id: conn.stable_id(),
            kind,
            remote: selected.remote_addr().clone(),
            rtt: stats.rtt,
            sent_packets: stats.sent_packets,
            lost_packets: stats.lost_packets,
            sent_bytes: stats.sent_bytes,
            lost_bytes: stats.lost_bytes,
        })
    }

    /// 当前连接的路径变化；流不持有连接，连接关闭后结束。先订阅再取路径快照，避免漏掉切换。
    pub fn path_events(&self) -> Option<PathEventStream> {
        self.inner.live_connection().map(|conn| conn.path_events())
    }
}

impl Inner {
    /// 服务端回应了这条连接：确认本设备被接受。
    ///
    /// 回应可能是迟到的：服务端已经在这之前关掉了这条连接（吊销设备、换了 endpoint），回复却照样能读出来。
    /// 这条连接上只有这里写“已连接”，再写一次就把刚记下的断开原因盖回去，门禁只看状态，见不到断开就不再重连，
    /// 要等下一条请求撞上死连接才会再动（#254）。所以这里先看关闭原因：对端关的按原因如实报断，本机自己关的
    /// 留给关它的一方写。
    #[track_caller]
    pub(super) fn confirm(&self, conn_id: usize) {
        let Some(conn) = self.current_conn(conn_id) else {
            tracing::debug!(
                conn_id,
                caller = %std::panic::Location::caller(),
                "dropped a stale confirm"
            );
            return;
        };
        *lock(&self.confirmed) = Some(conn_id);
        lock(&self.pacing).reset();
        let mut stats = lock(&self.stats);
        stats.last_confirmed = Some(SystemTime::now());
        stats.failed_dials = 0;
        drop(stats);
        let status = match conn.close_reason() {
            None => TunnelStatus::Connected,
            Some(ConnectionError::LocallyClosed) => return,
            Some(reason) => {
                let error = from_connection_error(&reason);
                tracing::debug!(
                    conn_id,
                    caller = %std::panic::Location::caller(),
                    code = error.code(),
                    "confirm on a closed connection"
                );
                TunnelStatus::Disconnected(error)
            }
        };
        self.set_status(status);
    }

    /// 当前连接还是 `conn_id` 时把它取出来。
    fn current_conn(&self, conn_id: usize) -> Option<Connection> {
        let attempt = lock(&self.attempt).clone()?;
        match attempt.outcome() {
            Some(Ok(conn)) if conn.stable_id() == conn_id => Some(conn),
            _ => None,
        }
    }

    /// 当前连接已经被对端关掉、可状态还写着“已连接”时，按关闭原因补记一次断开。
    ///
    /// 状态停在“已连接”、门禁却拿不到连接时，定时检查一失败就会被“要主人处理”的闸门挡住，没人再写断开（#254）。
    pub(super) fn report_closed(self: &Arc<Self>) {
        let Some(attempt) = lock(&self.attempt).clone() else {
            return;
        };
        let Some(Ok(conn)) = attempt.outcome() else {
            return;
        };
        let reason = conn
            .close_reason()
            .filter(|reason| !matches!(reason, ConnectionError::LocallyClosed));
        if let Some(reason) = reason {
            self.mark(
                conn.stable_id(),
                TunnelStatus::Disconnected(from_connection_error(&reason)),
            );
        }
    }

    pub(super) fn is_current(&self, conn_id: usize) -> bool {
        self.current_conn(conn_id).is_some()
    }

    /// 只有 `conn_id` 仍是当前连接时才更新状态，避免旧连接的事件覆盖新连接的状态。
    #[track_caller]
    pub(super) fn mark(&self, conn_id: usize, status: TunnelStatus) {
        if self.is_current(conn_id) {
            self.set_status(status);
        } else {
            tracing::debug!(
                conn_id,
                to = %status_brief(&status),
                caller = %std::panic::Location::caller(),
                "dropped a stale status"
            );
        }
    }

    /// 更新状态；客户端关闭后状态固定为 `Closed`。
    #[track_caller]
    pub(super) fn set_status(&self, status: TunnelStatus) {
        let caller = std::panic::Location::caller();
        self.status.send_if_modified(|current| {
            if *current == TunnelStatus::Closed || *current == status {
                return false;
            }
            let mut stats = lock(&self.stats);
            if *current == TunnelStatus::Connected {
                stats.disconnects = stats.disconnects.saturating_add(1);
            }
            if let TunnelStatus::Disconnected(err) = &status {
                stats.last_failure = Some(err.clone());
            }
            tracing::debug!(
                from = %status_brief(current),
                to = %status_brief(&status),
                %caller,
                "tunnel status"
            );
            *current = status;
            true
        });
    }
}

/// 状态日志只写错误码：断开原因的字节里可能带一次性令牌，不能原样进日志。
fn status_brief(status: &TunnelStatus) -> String {
    match status {
        TunnelStatus::Disconnected(err) => format!("Disconnected({})", err.code()),
        other => format!("{other:?}"),
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
