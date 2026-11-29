//! 壳发来的事件：网络变了、点“重试”、回到前台，以及换语言。网络变化合并连着来的回调，
//! 恢复连接先确认现有路径，不行就马上换新连接。

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, DeviceNetwork};
use wonton_tunnel::{TunnelClient, TunnelError, TunnelStatus};

use crate::l10n::{CATALOG, language};

use super::HomeLink;
use super::check;
use super::connection::LONG_OUTAGE;

/// 网络变了之后，现有连接限时确认：给 iroh 留出迁移路径的时间，不一上来就断流（ADR-0032）。
const NETWORK_CHANGE_DEADLINE: Duration = Duration::from_secs(4);
/// 系统的网络回调一次变化会连着来好几个，等这么久合成一次。
const NETWORK_CHANGE_SETTLE: Duration = Duration::from_millis(300);
/// 网络变化后，隔这么久还没连上就换一次握手。初始包同时发给所有候选地址，服务端按先到的那份认路径；那个地址要是有去
/// 无回，之后的重传都白费，只有新握手才可能换路径（Android 模拟器上实测：`10.0.2.2` 的回包源地址是 127.0.0.1，到不了
/// iroh，这次握手挂满 12 秒，下一次 9 毫秒连上）。只换这两次，之后留给最后一次走完建连时限：中继冷启动的握手本来就慢。
const NETWORK_CHANGE_REDIALS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(3)];

impl HomeLink {
    /// `NetworkChanged`：让 iroh 重新检查路径，取消旧网络上的建连，确认现有连接还通。在后台时只做第一件，回到前台再确认。
    pub(crate) fn network_changed(self: &Arc<Self>, network: DeviceNetwork) {
        self.lock_tracker().network_changed(network, Instant::now());
        self.recount();
        let change = self.network_changes.fetch_add(1, Ordering::SeqCst) + 1;
        let home = self.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(NETWORK_CHANGE_SETTLE).await;
            if home.network_changes.load(Ordering::SeqCst) != change {
                return;
            }
            let Some((endpoint, client)) = home.current_link().await else {
                // 连接还没建起来：网络回来了就马上再建，不等退避。
                if network != DeviceNetwork::None {
                    home.wake_establish();
                }
                return;
            };
            check::nudge_network(&endpoint).await;
            if *home.background.borrow() {
                return;
            }
            let has_network = network != DeviceNetwork::None;
            if has_network {
                client.retry_now();
            }
            let redials = async {
                for wait in NETWORK_CHANGE_REDIALS.into_iter().filter(|_| has_network) {
                    tokio::time::sleep(wait).await;
                    let superseded = home.network_changes.load(Ordering::SeqCst) != change;
                    if superseded || client.status() == TunnelStatus::Connected {
                        return;
                    }
                    client.retry_now();
                }
            };
            let (checked, ()) = tokio::join!(client.probe(NETWORK_CHANGE_DEADLINE), redials);
            if let Err(err) = checked {
                tracing::info!(
                    code = err.code(),
                    "tunnel check after a network change failed"
                );
                // 探测只断开不重拨，马上换新连接，不等下一次定时检查。
                if has_network && !*home.background.borrow() {
                    home.check(&client).await;
                }
            }
            home.recount();
        });
    }

    /// `RetryConnection`：清零退避，马上确认连接；没回应时限时结束进度，自动重连继续。
    pub(crate) fn retry(self: &Arc<Self>) -> Result<(), CoreError> {
        if self.lock_ticket().is_none() {
            return Err(CoreError::NotReady {
                reason: l10n!(CATALOG, language(), "home-no-connection-info"),
            });
        }
        self.lock_tracker().retry_started(Instant::now());
        self.recount();
        let home = self.clone();
        self.runtime.spawn(async move {
            if let Some((endpoint, client)) = home.current_link().await {
                check::nudge_network(&endpoint).await;
                client.retry_now();
                match tokio::time::timeout(LONG_OUTAGE, client.revalidate()).await {
                    Ok(Ok(_)) => {}
                    Ok(Err(err)) => tracing::info!(code = err.code(), "retry failed"),
                    Err(_) => tracing::info!(
                        "retry confirmation timed out; automatic reconnect continues"
                    ),
                }
            } else {
                // 上一次没建起来、正在退避：马上再建一次，结果由建连自己报出来。
                home.wake_establish();
            }
            home.lock_tracker().retry_finished();
            home.recount();
        });
        Ok(())
    }

    /// 主人手动刷新时，被拒绝过就再拨一次：这台设备可能刚被加回去。其他原因的断开本来就在自己重试。
    pub(crate) async fn retry_if_rejected(&self) {
        if let Some((_, client)) = self.current_link().await
            && client.status() == TunnelStatus::Disconnected(TunnelError::Unauthorized)
        {
            client.retry_now();
        }
    }

    /// 聊天正在补上断开期间的消息。追赶指示流同值也算一次变化，没变就不重算。
    pub(crate) fn set_catching_up(&self, catching_up: bool) {
        if self.lock_tracker().set_catching_up(catching_up) {
            self.recount();
        }
    }

    /// 挂起检测的布防跟着 App 的可见性走（`AppBackgrounded`），不看合成的后台状态：保持连接（ADR-0003）靠
    /// 前台服务减少进程被冻结的可能，但不豁免，冻结醒来也不会有 `AppForegrounded`，计时是唯一的检测手段。
    /// 回前台先保留检测，resume 检查完成后才关，避免网页抢先开流。
    pub(super) fn arm_suspend_gate(&self) {
        let client = self.lock_lifecycle_client();
        if let Some(client) = client.as_ref() {
            // dispatch 也会从原生壳的非运行时线程调用。
            let _runtime = self.runtime.enter();
            client.set_suspendable(true);
        }
    }

    pub(crate) fn language_changed(&self) {
        self.refresh_pairing_language();
        self.recount();
    }

    pub(super) async fn resume(self: Arc<Self>) {
        let started = Instant::now();
        let Some((endpoint, client)) = self.current_link().await else {
            self.wake_establish();
            return;
        };
        tracing::info!(elapsed = ?started.elapsed(), "STEP link");
        // 挂起期间网络可能变了（换 Wi-Fi、切蜂窝），让 iroh 重新检查网卡和路径。
        check::nudge_network(&endpoint).await;
        tracing::info!(elapsed = ?started.elapsed(), "STEP network_change");
        client.retry_now();
        tracing::info!(elapsed = ?started.elapsed(), "STEP retry_now");
        // 挂起久了，服务端已经放弃这条连接，手机却收不到关闭帧：限时确认，没有回应就立刻换新连接，
        // 不等 30 秒的空闲超时（见 ADR-0004 的真机实测）。
        if let Err(err) = client.revalidate().await {
            tracing::info!(code = err.code(), "tunnel check failed");
        }
        tracing::info!(elapsed = ?started.elapsed(), "STEP revalidate");
        // 这一趟可能撞上刚结束、已经失败的另一次检查（回来的确认、挂起检测自己那次），那样它立刻返回、连接还是
        // 死的：连接不是好的就再拨一次，别让它拖到空闲超时。
        if client.status() != TunnelStatus::Connected
            && let Err(err) = client.ping().await
        {
            tracing::info!(code = err.code(), "tunnel redial failed");
        }
        tracing::info!(elapsed = ?started.elapsed(), "STEP redial");
        {
            let current = self.lock_lifecycle_client();
            if let Some(client) = current.as_ref() {
                // 检查期间可能再次进后台或更换 Link，不能用本次 resume 开始时的状态覆盖它。
                client.set_suspendable(self.app_backgrounded.load(Ordering::SeqCst));
            }
        }
        self.recount();
        tracing::info!(
            elapsed = ?started.elapsed(),
            status = match client.status() {
                TunnelStatus::Idle => "idle",
                TunnelStatus::Connecting => "connecting",
                TunnelStatus::Connected => "connected",
                TunnelStatus::Disconnected(_) => "disconnected",
                TunnelStatus::Closed => "closed",
            },
            "checked the tunnel after coming back to the foreground"
        );
        // 后台时停下过取地址：地址还是过时就接着取。
        if self.addresses_stale.load(Ordering::Relaxed) && self.connected().await {
            self.spawn_address_refresh();
        }
    }

    /// 和服务端做一次往返（必要时重连）。状态由 `follow_connection` 跟着隧道客户端更新。
    pub(super) async fn check(&self, client: &TunnelClient) {
        if let Err(err) = client.ping().await {
            tracing::info!(code = err.code(), "tunnel check failed");
        }
        self.recount();
    }
}
