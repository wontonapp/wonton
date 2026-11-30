//! 社区插件：按星数列出，官方的、没有正式版本的都不算；关掉或连不上时说明原因。

use wonton_protocol::{PluginTrust, StoreFailure};

use super::super::super::fake_docker::FakeDocker;
use super::super::super::storefront::StoreConfig;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn community_plugins_are_listed_by_stars_without_official_ones() {
    let index = tempfile::tempdir().unwrap();
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    let bed = bed(index.path(), true).await;
    let (m, github) = (&bed.m, &bed.github);
    // acme/hello 是官方的；bob/hello 的插件 ID 和它一样；carol/empty 没有正式版本。
    release(github, "1.1.0", "nginx");
    let tool = compose("2.0.0", "nginx").replace("app.hello", "app.tool");
    github.publish(
        "bob/tool",
        "v2.0.0",
        &[("docker-compose.yml", &tool), ("icon.svg", ICON)],
    );
    let same_id = compose("1.0.0", "nginx");
    github.publish("bob/hello", "v1.0.0", &[("docker-compose.yml", &same_id)]);
    github.publish("carol/empty", "nightly", &[]);
    let old = compose("1.0.0", "nginx")
        .replace("app.hello", "app.old")
        .replace("x-wonton:\n", "x-wonton:\n  category: music\n");
    github.publish("dan/old", "v1.0.0", &[("docker-compose.yml", &old)]);
    *github.topic.lock().unwrap() = vec![
        ("acme/hello".into(), 50),
        ("bob/tool".into(), 9),
        ("bob/hello".into(), 3),
        ("carol/empty".into(), 1),
        ("dan/old".into(), 1),
    ];

    let listing = m.store_listing(&zh(), true).await;
    let community: Vec<_> = listing
        .community
        .plugins
        .iter()
        .map(|p| (p.source.as_str(), p.trust, p.stars))
        .collect();
    assert_eq!(
        community,
        [("github:bob/tool", PluginTrust::Community, Some(9))]
    );
    assert!(listing.community.fetched_at_ms.is_some());
    assert_eq!(listing.community.problem, None);
    let unreadable = &listing.community.unreadable;
    assert_eq!(unreadable.len(), 1, "没有正式版本的 carol/empty 不算读不懂");
    assert_eq!(unreadable[0].source, "github:dan/old");
    assert!(unreadable[0].reason.contains("category"));
    assert!(
        !github
            .tag_reads
            .lock()
            .unwrap()
            .contains(&"acme/hello".to_owned()),
        "官方插件不为了列表去读仓库"
    );

    let detail = m.store_plugin("github:bob/tool", &zh()).await.unwrap();
    assert_eq!(
        (detail.version.as_str(), detail.trust),
        ("2.0.0", PluginTrust::Community)
    );
    assert_eq!(detail.stars, Some(9));
    let official = m.store_plugin("github:acme/hello", &zh()).await.unwrap();
    assert_eq!(
        (official.version.as_str(), official.trust),
        ("1.0.0", PluginTrust::Official)
    );
}
#[tokio::test]
async fn the_store_says_why_community_plugins_are_missing() {
    let index = tempfile::tempdir().unwrap();
    write_index(index.path(), &compose("1.0.0", "nginx"), ICON);
    let off = bed(index.path(), false).await;
    let problem = off
        .m
        .store_listing(&zh(), true)
        .await
        .community
        .problem
        .unwrap();
    assert_eq!(problem.reason, StoreFailure::Disabled);

    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let offline = manager_with(engine, &dir)
        .with_github(super::super::github::GitHub::for_test("http://127.0.0.1:9"))
        .with_store(StoreConfig {
            index_dir: Some(index.path().to_owned()),
            community: true,
        });
    let listing = offline.store_listing(&zh(), true).await;
    assert_eq!(
        listing.community.problem.unwrap().reason,
        StoreFailure::Unreachable
    );
    // 官方插件在本地目录里，照常列出。
    assert_eq!(listing.official.plugins.len(), 1);
}
