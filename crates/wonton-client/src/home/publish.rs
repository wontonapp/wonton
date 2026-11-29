//! 把隧道的情况算成 ViewModel 并推送：变化才进视图，每包变化的样本按 [`STATS_INTERVAL`] 压住。

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use iroh::Endpoint;
use wonton_l10n::l10n;
use wonton_protocol::{
    ConnectionDetails, HomePath, HomeStatus, HomeViewModel, ProxySettings, RelayCurrent,
};
use wonton_tunnel::{TunnelClient, TunnelError, TunnelStatus};

use crate::l10n::{CATALOG, language};

use super::HomeLink;
use super::convert::{failure, millis, path_view, relay_check, status_view, unix_ms};
use super::failure;
use super::ticket::Ticket;

/// 发包数、丢包数、上次确认连上的时间和路径延迟每个包都在变：这些最多每秒进一次主 ViewModel，
/// 状态、路径类型和提示照常立刻推。没有这个间隔，隧道上每走一个包，主 ViewModel 都会整份重推
/// 一遍（iOS 模拟器实测约每秒 300 次）。
const STATS_INTERVAL: Duration = Duration::from_secs(1);

impl HomeLink {
    pub(super) fn recount(&self) {
        self.recount.send_replace(());
        // 没有连接可跟（建连失败、在等下一次）时没有 `follow_connection`，这里自己重算。
        self.republish_unlinked();
    }

    /// 把隧道的情况算成 ViewModel，有变化才推送。视图已归别的连接时返回 [`Published::Superseded`]，
    /// 调用方该退出了；否则返回多久之后要重新算一次。
    pub(super) fn publish(
        &self,
        tunnel: &TunnelStatus,
        endpoint: &Endpoint,
        client: &TunnelClient,
        proxy: &ProxySettings,
    ) -> Published {
        let now = Instant::now();
        let status = status_view(tunnel);
        let connected = status == HomeStatus::Connected;
        let path = client.path();
        let quality = {
            let mut quality = self.lock_quality();
            match path.as_ref() {
                Some(path) if connected => quality.observe(now, path),
                _ => quality.reset(),
            }
        };
        let path = path.map(path_view);
        let relay = relay_check(endpoint);
        let stats = client.stats();
        let mut tracker = self.lock_tracker();
        let last_failure = stats.last_failure.as_ref().map(failure);
        tracker.observe_drops(stats.disconnects, last_failure, connected);
        if let Some(recovery) = tracker.observe(&status, relay, stats.failed_dials, now) {
            let outage_ms = recovery.outage.as_millis();
            tracing::info!(outage_ms, trigger = recovery.trigger, "connection restored");
        }
        let notice = tracker.notice(&status, now);
        let just_recovered = tracker.just_recovered(&notice, now);
        let details = ConnectionDetails {
            network: tracker.network(),
            relay: tracker.relay(),
            server: tracker.server_check(&status, now),
            last_connected_at_ms: stats.last_confirmed.and_then(unix_ms),
            handshake_ms: stats.handshake.map(millis),
            disconnects: self.disconnects(stats.disconnects),
            failed_dials: stats.failed_dials,
            sent_packets: stats.sent_packets,
            lost_packets: stats.lost_packets,
            quality: quality.quality,
            loss_per_mille: quality.loss_per_mille,
            rtt_ms: quality.rtt_ms,
            last_failure: stats
                .last_failure
                .as_ref()
                .map(|error| failure::summary(error, language())),
            diagnostic: stats
                .last_failure
                .as_ref()
                .map(|error| self.failure_diagnostic(error)),
            addresses_stale: self.addresses_stale.load(Ordering::Relaxed),
            udp_flows: client.udp_flows(),
            udp_buffer_evicted_datagrams: client.udp_buffer_evicted(),
        };
        let tick = tracker.next_tick(connected, now);
        drop(tracker);
        let stats_due = connected && self.stats_due(now);
        let mut withheld = false;
        // 视图里的本地代理不是这条连接的，说明连接信息已被换过（换了服务器或重连），视图归新的
        // 连接管：这里再写会把 start 刚写下的 Connecting 盖回 Connected，而新连接的 proxy 还没进
        // 视图，App 会以为已经连上，这期间发的请求全部按“连不上”失败（#826）。判据放在
        // send_if_modified 的闭包里，和 start 的视图写同锁，中间插不进别的写。
        let superseded = std::cell::Cell::new(false);
        let changed = self.view.send_if_modified(|view| {
            if view.proxy.as_ref() != Some(proxy) {
                superseded.set(true);
                return false;
            }
            let mut details = details;
            let mut path = path;
            if connected && !stats_due {
                withheld |= preserve_samples(&mut details, &mut path, view);
            }
            // 设置页要标出正在用的那台；中继路径才有。压住的样本已经回到 path 上，这里不再单独限流。
            let current_relay = connected
                .then_some(path.as_ref())
                .flatten()
                .and_then(|path| {
                    path.relay_url.clone().map(|url| RelayCurrent {
                        url,
                        rtt_ms: Some(path.rtt_ms),
                    })
                });
            let changed = view.status != status
                || view.path != path
                || view.current_relay != current_relay
                || view.notice != notice
                || view.just_recovered != just_recovered
                || view.details != details;
            view.status = status;
            view.path = path;
            view.notice = notice;
            view.just_recovered = just_recovered;
            view.current_relay = current_relay;
            view.details = details;
            changed
        });
        if superseded.get() {
            return Published::Superseded;
        }
        if changed && stats_due {
            *self.lock_stats_at() = Some(now);
        }
        // 有被压住的样本就到点再算一次，连接页每秒最多拿到一次新数字。
        let stats_tick = withheld.then(|| match *self.lock_stats_at() {
            Some(at) => STATS_INTERVAL.saturating_sub(now.duration_since(at)),
            None => STATS_INTERVAL,
        });
        Published::Tick(match (tick, stats_tick) {
            (Some(tick), Some(stats)) => Some(tick.min(stats)),
            (tick, stats) => tick.or(stats),
        })
    }

    fn failure_diagnostic(&self, error: &TunnelError) -> String {
        let ticket = self.lock_ticket();
        match ticket.as_deref().and_then(|text| Ticket::parse(text).ok()) {
            Some(ticket) => {
                failure::redact_relays(ticket.relays(), &failure::diagnostic(error, language()))
            }
            None => l10n!(CATALOG, language(), "home-diagnostic-unavailable"),
        }
    }

    /// 这台服务器上断开过几次：换掉的旧连接上的加上现在这条连接上的。
    fn disconnects(&self, current: u32) -> u32 {
        self.carried_disconnects
            .load(Ordering::SeqCst)
            .saturating_add(current)
    }

    /// 距上次把每包变化的计数写进主 ViewModel 过了多久；还没推过就是到期。
    fn stats_due(&self, now: Instant) -> bool {
        match *self.lock_stats_at() {
            Some(at) => now.duration_since(at) >= STATS_INTERVAL,
            None => true,
        }
    }
}

/// 一次 [`HomeLink::publish`] 的结果：视图已归别的连接（这个 watcher 该退出了），或者照常发布
/// 完，返回多久之后要重新算一次。
pub(super) enum Published {
    Superseded,
    Tick(Option<Duration>),
}

fn preserve_samples(
    details: &mut ConnectionDetails,
    path: &mut Option<HomePath>,
    view: &HomeViewModel,
) -> bool {
    let mut withheld = details.sent_packets != view.details.sent_packets
        || details.lost_packets != view.details.lost_packets
        || details.last_connected_at_ms != view.details.last_connected_at_ms
        || details.udp_flows != view.details.udp_flows
        || details.udp_buffer_evicted_datagrams != view.details.udp_buffer_evicted_datagrams
        || details.loss_per_mille != view.details.loss_per_mille
        || details.rtt_ms != view.details.rtt_ms;
    details.sent_packets = view.details.sent_packets;
    details.lost_packets = view.details.lost_packets;
    details.last_connected_at_ms = view.details.last_connected_at_ms;
    details.udp_flows = view.details.udp_flows.clone();
    details.udp_buffer_evicted_datagrams = view.details.udp_buffer_evicted_datagrams;
    details.loss_per_mille = view.details.loss_per_mille;
    details.rtt_ms = view.details.rtt_ms;
    if let (Some(new), Some(old)) = (path, &view.path) {
        withheld |= new.rtt_ms != old.rtt_ms;
        new.rtt_ms = old.rtt_ms;
    }
    withheld
}
