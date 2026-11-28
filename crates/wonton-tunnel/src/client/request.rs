//! 请求发送：开流、写入请求类型，以及在隧道上的一次往返。

use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use iroh::endpoint::{Connection, RecvStream, SendStream};
use tracing::debug;

use super::{
    TunnelClient, TunnelError, lock,
    streams::{StreamCounters, StreamLease, open_stream},
};
use crate::{forward, wire::Request};

/// 隧道上的一条流，已写入请求类型。
#[derive(Debug)]
pub(crate) struct TunnelStream {
    pub(crate) send: SendStream,
    pub(crate) recv: RecvStream,
    /// 承载这条流的连接，用于在服务端回状态后把它标记为已授权。
    pub(crate) conn_id: usize,
    pub(crate) _lease: StreamLease,
}

impl TunnelStream {
    /// 这条流所属客户端的计数：判活看它记下的新数据。
    pub(crate) fn counters(&self) -> &Arc<StreamCounters> {
        self._lease.counters()
    }

    /// 复位流的两个方向。
    pub(crate) fn abort(&mut self) {
        forward::abort(&mut self.send, &mut self.recv);
    }
}

impl TunnelClient {
    /// 催一下定时检查：请求在隧道流上迟迟等不到服务端回执时，立即确认一次连接，不等下一个
    /// 检查周期。确认的时限和判死证据与定时检查相同，不会因为催得早而误判慢中继。
    /// 没人在等时存一个许可，下一次等待马上返回。
    pub fn nudge_check(&self) {
        self.inner.check_nudge.notify_one();
    }

    /// 等下一次 [`Self::nudge_check`]。定时检查的循环和睡眠一起等它。
    pub async fn wait_for_check_nudge(&self) {
        self.inner.check_nudge.notified().await;
    }

    /// 确认隧道可用：必要时建连，再和服务端做一次往返，确认本设备已获授权。
    ///
    /// 返回这次调用的总耗时；已有连接时约等于一个往返时间，需要建连时包含建连时间。
    pub async fn ping(&self) -> Result<Duration, TunnelError> {
        let started = Instant::now();
        let mut stream = self.open(Request::Ping).await?;
        stream.send.finish().ok();
        self.read_status(&mut stream.recv, stream.conn_id).await?;
        Ok(started.elapsed())
    }

    /// 开一条流并写入请求类型，不等服务端回状态，调用方可以紧接着发送数据。
    pub(crate) async fn open(&self, request: Request) -> Result<TunnelStream, TunnelError> {
        self.inner.observe_resume(false);
        // 打开了 fail-fast 的调用方（联邦出站）：退避期间立刻失败，调用方自己会重试。建连正在进行
        // （不在退避）时照常共用它的结果（ADR-0032）；有连接时照常在现有连接上开流。
        if self.inner.fail_fast.load(Ordering::Relaxed)
            && self.inner.live_connection().is_none()
            && lock(&self.inner.pacing)
                .not_before()
                .is_some_and(|not_before| not_before > tokio::time::Instant::now())
        {
            return Err(TunnelError::transport("建连在退避中"));
        }
        let mut retried = false;
        loop {
            let conn = self.connection().await?;
            match open_stream(&conn, request, &self.inner.streams).await {
                Ok(stream) => return Ok(stream),
                // 连接恰好在检查之后断开。这时还没发出任何数据，换一条新连接重试一次是安全的。
                Err(TunnelError::TransportUnavailable { .. }) if !retried => {
                    debug!("开流失败，换新连接重试：transport-unavailable");
                    retried = true;
                }
                Err(err) => return Err(err),
            }
        }
    }

    /// 在指定的连接上做一次往返，不经过 [`Self::connection`]。
    pub(super) async fn ping_on(&self, conn: &Connection) -> Result<(), TunnelError> {
        let mut stream = open_stream(conn, Request::Ping, &self.inner.streams).await?;
        stream.send.finish().ok();
        self.read_status(&mut stream.recv, stream.conn_id).await
    }
}
