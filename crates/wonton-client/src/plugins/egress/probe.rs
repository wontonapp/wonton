//! 探测结果够不够新、代理配没配。

use std::time::{SystemTime, UNIX_EPOCH};

use wonton_protocol::{EgressProxySettings, EgressProxySource};

/// 核心的探测结果超过 1 分钟算旧，这时它在后台再测，要等 5 秒以上。
const PROBE_FRESH_MS: u64 = 60_000;

/// 没配代理，或者手上的探测结果够新，不用接着取。
pub(super) fn probe_settled(settings: &EgressProxySettings) -> bool {
    if !configured(settings) {
        return true;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0));
    settings
        .plugin_path
        .as_ref()
        .is_some_and(|probe| now.saturating_sub(probe.probed_at_ms) < PROBE_FRESH_MS)
}

pub(super) fn configured(settings: &EgressProxySettings) -> bool {
    settings.source == EgressProxySource::Plugin || settings.url.is_some()
}
