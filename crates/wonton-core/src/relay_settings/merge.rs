use std::collections::BTreeMap;

use iroh::RelayUrl;
use wonton_protocol::RelaySource;
use wonton_tunnel::relays::{RelayTable, canonical_url, n0_relays};

use super::owner::OwnerLayer;

pub(super) fn sources(
    builtin: &RelayTable,
    signed: &RelayTable,
    owner: &OwnerLayer,
    from_env: bool,
) -> BTreeMap<RelayUrl, RelaySource> {
    let mut sources = sources_of(builtin, signed, owner);
    if from_env {
        for relay in owner.relays.relays() {
            sources.insert(canonical_url(relay.url.clone()), RelaySource::Env);
        }
    }
    sources
}

pub(super) fn sources_of(
    builtin: &RelayTable,
    signed: &RelayTable,
    owner: &OwnerLayer,
) -> BTreeMap<RelayUrl, RelaySource> {
    let mut sources = BTreeMap::new();
    // n0 兜底是内置来源，不管它从哪一层被加回来。
    for relay in n0_relays(0) {
        sources.insert(relay.url, RelaySource::Builtin);
    }
    for relay in builtin.relays() {
        sources.insert(canonical_url(relay.url.clone()), RelaySource::Builtin);
    }
    for relay in signed.relays() {
        sources.insert(canonical_url(relay.url.clone()), RelaySource::Signed);
    }
    for relay in owner.relays.relays() {
        sources.insert(canonical_url(relay.url.clone()), RelaySource::Settings);
    }
    sources
}

/// 底层来源里出现过的地址。存主人的配置文件时，这些地址里没被主人保留的记为删除。
pub(super) fn lower_urls(base: &RelayTable) -> Vec<RelayUrl> {
    let mut urls: Vec<RelayUrl> = base
        .relays()
        .iter()
        .map(|relay| relay.url.clone())
        .collect();
    urls.extend(base.remove().iter().cloned());
    urls.sort_by(|left, right| left.as_str().cmp(right.as_str()));
    urls.dedup();
    urls
}

/// 内置、签名两层当底，主人配置盖上去；n0 关掉时把它从结果里删掉，除非主人自己显式列了。
pub(super) fn resolve(base: &RelayTable, owner: &OwnerLayer) -> RelayTable {
    let table = owner.relays.overlay(base);
    if owner.n0 {
        return table.with_n0_last(true);
    }
    let explicit: std::collections::BTreeSet<RelayUrl> = owner
        .relays
        .relays()
        .iter()
        .map(|relay| relay.url.clone())
        .collect();
    let n0: Vec<RelayUrl> = n0_relays(0)
        .map(|relay| relay.url)
        .filter(|url| !explicit.contains(url))
        .collect();
    table.without_urls(&n0)
}
