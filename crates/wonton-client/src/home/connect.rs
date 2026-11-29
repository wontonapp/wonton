//! 连接信息的保存与查询、本机代理地址，以及连接不通时的拦截判断。连接本身在 [`super::establish`] 里建。

use std::sync::Arc;

use iroh::Endpoint;
use url::Url;
use wonton_protocol::{CoreError, HomeFailure, HomeStatus};
use wonton_tunnel::TunnelClient;

use super::HomeLink;
use super::ticket::Ticket;

impl HomeLink {
    /// `ConnectHome`：校验并保存连接信息，然后在后台建连。和当前用的连接信息相同时什么都不做：
    /// 连接断了会自动重连，重建反而会让正在用本地代理的 WebView 断开。
    ///
    pub(crate) fn connect(self: &Arc<Self>, text: &str) -> Result<(), CoreError> {
        let ticket = Ticket::parse(text).map_err(|reason| CoreError::InvalidInput { reason })?;
        if self.lock_ticket().as_deref() == Some(text) {
            return Ok(());
        }
        self.storage.save_ticket(text)?;
        self.start(text.to_owned(), ticket);
        Ok(())
    }

    /// 当前的隧道客户端；还没有连接信息时为空。
    pub(crate) async fn tunnel(&self) -> Option<TunnelClient> {
        self.current_link().await.map(|(_, client)| client)
    }

    pub(super) async fn current_link(&self) -> Option<(Endpoint, TunnelClient)> {
        let current = self.link.lock().await;
        current
            .as_ref()
            .map(|link| (link.endpoint.clone(), link.client.clone()))
    }

    /// 核心自己的地址；还没有连接信息时为空。
    pub(crate) fn core_url(&self) -> Option<Url> {
        self.core_url
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// 已知连不上家里的服务器时给出原文（进“详情”），否则为空。核心自己经隧道的请求（好友、资料、成员这些）
    /// 在发出前先过这道闸：已知不通就立刻失败成“连不上家里的服务器”，不等各自的 30 秒超时。
    ///
    /// 只拦传输不通：断开着，或传输断开后自动重试回到的“连接中”（状态在两者之间来回跳，只看“断开”会时拦时不拦）。
    /// 被拒绝、上游没就绪这些不拦：服务器连得上，请求本身就是恢复的路（主人放行设备后，下一次请求经代理重新建连）。
    /// 第一次建连、回前台和网络恢复后的新一轮建连也不拦。WebView 的流量不经这道闸（ADR-0032）。
    pub(crate) fn tunnel_outage(&self) -> Option<String> {
        let view = self.view();
        let unreachable = match &view.status {
            HomeStatus::Disconnected { reason, .. } => *reason == HomeFailure::TransportUnavailable,
            HomeStatus::Connecting => {
                self.lock_tracker().known_failure() == Some(HomeFailure::TransportUnavailable)
            }
            HomeStatus::Connected | HomeStatus::NotConfigured => false,
        };
        unreachable.then(|| view.details.last_failure.unwrap_or_default())
    }
    /// 配对时填的设备名；`ConnectHome` 给的连接信息里没有，存储坏了也为空。
    pub(crate) fn device_name(&self) -> Option<String> {
        let ticket = Ticket::parse(self.lock_ticket().as_deref()?).ok()?;
        ticket.device_name().map(str::to_owned)
    }

    /// 连接信息是不是扫码配对来的：只有配对生成的连接信息里有设备名，测试用的 `ConnectHome` 没有。
    pub(crate) fn paired_with_code(&self) -> bool {
        self.device_name().is_some()
    }
}
