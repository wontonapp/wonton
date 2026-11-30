//! 官方索引从 GitHub 取：重启后留住旧索引并说明它为什么旧，坏的、卡住的索引，raw 挂了走 API，引导页的缓存。

use std::sync::atomic::Ordering;

use serde_json::{Value, json};
use wonton_protocol::StoreFailure;

use super::common::*;

#[tokio::test]
async fn the_last_index_survives_a_restart_and_says_why_it_is_old() {
    let data = tempfile::tempdir().unwrap();
    let (github, m) = online(&data).await;
    github.publish_index(index_json(&compose("1.0.0", "nginx")));
    let listing = m.store_listing(&zh(), true).await;
    assert_eq!(listing.official.plugins.len(), 1);
    assert_eq!(listing.official.problem, None);
    let fetched_at = listing.official.fetched_at_ms;
    assert!(fetched_at.is_some());
    drop(m);

    let (github, m) = online(&data).await;
    github.broken.store(true, Ordering::Relaxed);
    let listing = m.store_listing(&zh(), false).await;
    assert_eq!(listing.official.plugins.len(), 1, "用磁盘上的那份");
    assert_eq!(
        listing.official.fetched_at_ms, fetched_at,
        "时间是取到它的时候"
    );
    assert_eq!(
        listing.official.problem.unwrap().reason,
        StoreFailure::Unreachable
    );
}
#[tokio::test]
async fn a_broken_index_is_not_saved_and_a_hang_is_called_a_timeout() {
    let data = tempfile::tempdir().unwrap();
    let (github, m) = online(&data).await;
    github.publish_index(b"{}".to_vec());
    let listing = m.store_listing(&zh(), true).await;
    assert!(listing.official.plugins.is_empty());
    assert_eq!(listing.official.fetched_at_ms, None);
    assert_eq!(
        listing.official.problem.unwrap().reason,
        StoreFailure::InvalidIndex
    );
    assert!(
        !data
            .path()
            .join("plugins/store/official-index.json")
            .exists()
    );

    let (github, m) = online(&data).await;
    github.hanging.store(true, Ordering::Relaxed);
    let listing = m.store_listing(&zh(), true).await;
    assert_eq!(
        listing.official.problem.unwrap().reason,
        StoreFailure::Timeout
    );
}
#[tokio::test]
async fn the_index_comes_through_the_api_when_raw_is_down() {
    let data = tempfile::tempdir().unwrap();
    let (github, m) = online(&data).await;
    github.publish_index(index_json(&compose("1.0.0", "nginx")));
    github.raw_broken.store(true, Ordering::Relaxed);
    let listing = m.store_listing(&zh(), true).await;
    assert_eq!(listing.official.plugins.len(), 1);
    assert_eq!(listing.official.problem, None);

    let (github, m) = online(&tempfile::tempdir().unwrap()).await;
    github.raw_broken.store(true, Ordering::Relaxed);
    github.api_limited.store(true, Ordering::Relaxed);
    let listing = m.store_listing(&zh(), true).await;
    assert_eq!(
        listing.official.problem.unwrap().reason,
        StoreFailure::RateLimited
    );
}
#[tokio::test]
async fn onboarding_keeps_a_cached_catalog_when_the_official_source_breaks() {
    let data = tempfile::tempdir().unwrap();
    let (github, m) = online(&data).await;
    let mut index: Value = serde_json::from_slice(&index_json(&compose("1.0.0", "nginx"))).unwrap();
    index["onboarding"] = json!({
        "agents": [],
        "needs": [],
        "prompts": [{"en": "What can you help me with"}]
    });
    github.publish_index(serde_json::to_vec(&index).unwrap());
    let (first, first_problem, _) = m.onboarding_store_listing(&zh()).await;
    assert!(first.onboarding.is_some());
    assert_eq!(first_problem, None);
    drop(m);

    let (github, m) = online(&data).await;
    github.broken.store(true, Ordering::Relaxed);
    let (cached, problem, _) = m.onboarding_store_listing(&zh()).await;
    assert!(cached.onboarding.is_some());
    assert_eq!(problem.unwrap().reason, StoreFailure::Unreachable);
}
