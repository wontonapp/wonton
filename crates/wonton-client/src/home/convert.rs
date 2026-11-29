//! 转成 ViewModel 的取值：隧道状态、路径和失败原因。文本按当前语言写，向家里取的中继状态只读。

use std::time::Duration;

use iroh::{Endpoint, TransportAddr, Watcher};
use wonton_l10n::l10n;
use wonton_protocol::{ConnectionCheck, HomeFailure, HomePath, HomeStatus};
use wonton_tunnel::relays::is_public_relay;
use wonton_tunnel::{PathInfo, PathKind, TunnelError, TunnelStatus};

use crate::l10n::{CATALOG, language};

use super::failure;

/// 手机连不连得上中继：连得上说明手机能上网，这时家里没有回应，多半是家里的问题。没配中继时无从判断。
/// 中继拒绝令牌单独成类：这不是等一等就会好的失败，界面要说清；有中继连着时仍算连得上。
pub(super) fn relay_check(endpoint: &Endpoint) -> ConnectionCheck {
    let relays = endpoint.home_relay_status().get();
    if relays.is_empty() {
        ConnectionCheck::Unknown
    } else if relays.iter().any(iroh::endpoint::RelayStatus::is_connected) {
        ConnectionCheck::Ok
    } else if relays
        .iter()
        .any(|relay| relay.auth_denied_reason().is_some())
    {
        ConnectionCheck::Rejected
    } else {
        ConnectionCheck::Failing
    }
}

pub(super) fn unix_ms(time: std::time::SystemTime) -> Option<u64> {
    let since = time.duration_since(std::time::UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

pub(super) fn millis(took: Duration) -> u32 {
    u32::try_from(took.as_millis()).unwrap_or(u32::MAX)
}

pub(super) fn status_view(status: &TunnelStatus) -> HomeStatus {
    match status {
        TunnelStatus::Idle | TunnelStatus::Connecting => HomeStatus::Connecting,
        TunnelStatus::Connected => HomeStatus::Connected,
        TunnelStatus::Disconnected(err) => HomeStatus::Disconnected {
            reason: failure(err),
            message: failure::summary(err, language()),
        },
        TunnelStatus::Closed => HomeStatus::Disconnected {
            reason: HomeFailure::TransportUnavailable,
            message: l10n!(CATALOG, language(), "home-tunnel-closed"),
        },
    }
}

pub(super) fn failure(err: &TunnelError) -> HomeFailure {
    match err {
        TunnelError::Unauthorized => HomeFailure::Unauthorized,
        TunnelError::UpstreamUnavailable => HomeFailure::UpstreamUnavailable,
        TunnelError::Protocol { .. } => HomeFailure::Protocol,
        _ => HomeFailure::TransportUnavailable,
    }
}

pub(super) fn path_view(path: PathInfo) -> HomePath {
    let public_relay = match &path.remote {
        TransportAddr::Relay(url) => is_public_relay(url),
        _ => false,
    };
    // 只有中继路径才挂着中继地址；直连路径的对端就是服务器的 IP。
    let relay_url = match &path.remote {
        TransportAddr::Relay(url) if path.kind == PathKind::Relay => {
            Some(wonton_tunnel::relays::relay_url_text(url))
        }
        _ => None,
    };
    HomePath {
        relay: path.kind == PathKind::Relay,
        public_relay,
        lan: path.is_lan(),
        rtt_ms: u32::try_from(path.rtt.as_millis()).unwrap_or(u32::MAX),
        relay_url,
    }
}
