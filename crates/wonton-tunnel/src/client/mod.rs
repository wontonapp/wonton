//! 隧道客户端：所有请求复用一条到服务端的连接；连接断开后，下一次使用时自动重连。
//!
//! 同一时刻最多一次建连，失败后按 [`Pacing`] 退避，等待期间的请求共享下一次的结果（ADR-0032）。建连放在独立的
//! 任务里：等它的请求超时走了，建连也不会被丢下重来。

mod attempt;
mod check;
mod connect;
mod path;
mod ports;
mod request;
mod response;
mod state;
mod sticky;
pub(crate) mod streams;
mod suspend;

use attempt::Attempt;
use check::SlowPath;
pub use connect::DIAL_DEADLINE;
use connect::DialTiming;
pub(crate) use connect::was_rejected;
pub use path::{PathInfo, PathKind, PreferRealPaths, is_fake_ip, path_selector};
pub(crate) use request::TunnelStream;
pub(super) use state::lock;
pub use state::{TunnelStats, TunnelStatus};
use streams::StreamCounters;
pub use streams::TunnelStreamStats;
pub use suspend::SuspendClock;

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};

use iroh::{Endpoint, EndpointAddr, EndpointId};
use tokio::sync::{Notify, watch};

pub(super) use crate::error::TunnelError;
use crate::{
    pacing::Pacing,
    wire::{ALPN, CLOSE_NORMAL},
};

/// 到一台服务端的隧道客户端。克隆得到的是同一个客户端，共享同一条连接。
#[derive(Debug, Clone)]
pub struct TunnelClient {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    endpoint: Endpoint,
    /// 这台客户端建连用的 ALPN。隧道的默认 [`ALPN`]，联邦用 [`crate::federation::FEDERATION_ALPN`]。
    alpn: &'static [u8],
    server: Mutex<EndpointAddr>,
    /// 当前的建连尝试。同一时刻最多一次建连，并发请求共享它的结果。
    attempt: Mutex<Option<Arc<Attempt>>>,
    status: watch::Sender<TunnelStatus>,
    closed: AtomicBool,
    pacing: Mutex<Pacing>,
    stats: Mutex<TunnelStats>,
    streams: Arc<StreamCounters>,
    /// 服务端确认过的连接：没确认就断开的（比如被拒绝）要退避，确认过的断开了可以马上重连。
    confirmed: Mutex<Option<usize>>,
    /// 退避期间的新请求立即失败，不等正在退避的那次建连。设备隧道保持默认（等，最多
    /// [`HOLD_DEADLINE`](connect::HOLD_DEADLINE)）；联邦出站打开它，见 [`TunnelClient::set_fail_fast_during_backoff`]。
    fail_fast: AtomicBool,
    slow_path: Mutex<Option<SlowPath>>,
    clock: Option<Arc<dyn SuspendClock>>,
    suspension: Mutex<suspend::Suspension>,
    /// 当前连接的数据报分发器，第一次开 UDP 流向时建；连接换了就换。
    datagrams: Mutex<Option<Arc<crate::udp::mux::DatagramMux>>>,
    /// 请求在隧道流上迟迟等不到服务端回执时催一下定时检查：立即确认一次，不等下一个检查周期
    /// 存一个许可，催多次合成一次。
    check_nudge: Notify,
    /// 建连时等多久：前几次（冷启动）用 `cold`，之后用 `warm`。
    dial: Mutex<DialTiming>,
    sticky: Mutex<sticky::StickyRelay>,
}

impl TunnelClient {
    /// 用已绑定的 endpoint 连接 `server`。不会立即建连，第一次使用时才连。
    ///
    /// `server` 可以只有 endpoint ID（靠 endpoint 配置的地址发现找到服务端），也可以带上中继地址和
    /// 直连地址。
    pub fn new(endpoint: Endpoint, server: impl Into<EndpointAddr>) -> Self {
        Self::with_clock(endpoint, server.into(), ALPN, None)
    }

    /// ALPN 不同的调用方（如联邦，[`crate::federation::FEDERATION_ALPN`]）用它换协议名；重连、退避、
    /// 探活都和 [`Self::new`] 的一样。
    pub fn with_alpn(
        endpoint: Endpoint,
        server: impl Into<EndpointAddr>,
        alpn: &'static [u8],
    ) -> Self {
        Self::with_clock(endpoint, server.into(), alpn, None)
    }

    /// 注入挂起检测的双时钟；不改变 QUIC 和主动检查的时限。
    #[doc(hidden)]
    pub fn with_suspend_clock(
        endpoint: Endpoint,
        server: impl Into<EndpointAddr>,
        clock: Arc<dyn SuspendClock>,
    ) -> Self {
        Self::with_clock(endpoint, server.into(), ALPN, Some(clock))
    }

    fn with_clock(
        endpoint: Endpoint,
        server: EndpointAddr,
        alpn: &'static [u8],
        clock: Option<Arc<dyn SuspendClock>>,
    ) -> Self {
        let (status, _) = watch::channel(TunnelStatus::Idle);
        Self {
            inner: Arc::new(Inner {
                endpoint,
                alpn,
                server: Mutex::new(server),
                attempt: Mutex::new(None),
                status,
                closed: AtomicBool::new(false),
                pacing: Mutex::default(),
                stats: Mutex::default(),
                streams: Arc::default(),
                confirmed: Mutex::new(None),
                fail_fast: AtomicBool::new(false),
                slow_path: Mutex::new(None),
                clock,
                suspension: Mutex::default(),
                datagrams: Mutex::default(),
                check_nudge: Notify::new(),
                dial: Mutex::default(),
                sticky: Mutex::default(),
            }),
        }
    }

    /// 服务端的 endpoint ID。
    pub fn server_id(&self) -> EndpointId {
        lock(&self.inner.server).id
    }

    /// 换服务端的地址，下一次建连时生效。服务器换了 IP 时，新地址由核心告诉 App（ADR-0032）。
    pub fn set_server_addr(&self, server: EndpointAddr) {
        *lock(&self.inner.server) = server;
    }

    /// 建连的时限：`allowance` 里还有名额时等 `cold`，用完之后等 `warm`。名额每次建连扣一个，是调用方
    /// 手里的计数——同一条连接断了重拨也不重新给。冷启动的慢设备（首次启动、冷缓存、x86 模拟器上跑翻译后的
    /// arm64 包）上一次握手比 [`DIAL_DEADLINE`] 久得多，首批建连要放宽；用完这批还是按 `warm` 放弃，
    /// 服务器真没了不会变慢。不设时全部用 [`DIAL_DEADLINE`]。
    pub fn set_dial_deadline(&self, allowance: Arc<AtomicU32>, cold: Duration, warm: Duration) {
        *lock(&self.inner.dial) = DialTiming {
            allowance,
            cold,
            warm,
        };
    }

    /// 退避期间的新请求立即失败（transport 错误），不共用正在退避的那次建连的结果。默认关闭：
    /// 等当前尝试，最多 [`HOLD_DEADLINE`](connect::HOLD_DEADLINE)（ADR-0032）。联邦出站打开它：本机 Tuwunel 的联邦请求
    /// 自己会重试，替它等只会把 CONNECT 挂满退避。第一次使用前调用。
    pub fn set_fail_fast_during_backoff(&self) {
        self.inner.fail_fast.store(true, Ordering::Relaxed);
    }

    /// 关闭客户端：断开当前连接，之后的请求都返回 [`TunnelError::Closed`]。
    ///
    /// endpoint 归调用方所有，由调用方关闭。
    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::SeqCst);
        self.set_suspendable(false);
        if let Some(conn) = self.inner.live_connection() {
            conn.close(CLOSE_NORMAL, b"client closed");
        }
        if let Some(attempt) = lock(&self.inner.attempt).take() {
            attempt.task.abort();
        }
        self.inner.status.send_replace(TunnelStatus::Closed);
    }
}
