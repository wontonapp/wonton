//! 添加的来源：仓库只列一次、重启后还在、不是插件也不是索引就拒绝；第三方索引的插件未经审核，只跟那一个索引。

use std::collections::BTreeMap;

use wonton_protocol::{PluginTrust, SourceKind};

use super::super::super::PluginPackage;
use super::super::super::UpgradeTo;
use super::super::super::fake_docker::FakeDocker;
use super::super::super::github::GitHub;
use super::super::super::package_files::PackageFiles;
use super::super::super::storefront::index::IndexEntry;
use super::super::github::{FakeGitHub, zh};
use super::super::manager::manager_with;

use super::common::*;

#[tokio::test]
async fn an_added_repository_is_listed_once_under_added_sources() {
    let (github, _docker, m, _dir) = manager().await;
    let compose = hello("1.0.0", "");
    github.publish(REPO, "v1.0.0", &[("docker-compose.yml", &compose)]);
    github.publish_at_head(REPO, &[("docker-compose.yml", &compose)]);
    *github.topic.lock().unwrap() = vec![(REPO.to_owned(), 3)];

    let added = m
        .add_store_source("https://github.com/acme/hello.git", &zh())
        .await
        .unwrap();
    assert_eq!(added.address, "github:acme/hello");
    assert_eq!(added.kind, SourceKind::Repo);
    assert_eq!(added.provider, "github.com/acme/hello");
    assert_eq!(added.section.plugins[0].id, "app.hello");
    assert_eq!(added.section.plugins[0].trust, PluginTrust::Community);

    let store = m.store_listing(&zh(), false).await;
    assert_eq!(store.added.len(), 1);
    assert!(store.community.plugins.is_empty(), "不在社区里再列一次");

    let again = m.add_store_source("acme/hello", &zh()).await.unwrap_err();
    assert_eq!(again.kind(), "conflict", "{again}");

    m.remove_store_source("github:acme/hello", &zh()).unwrap();
    assert!(m.store_listing(&zh(), false).await.added.is_empty());
}

#[tokio::test]
async fn added_sources_survive_a_restart() {
    let (github, client): (FakeGitHub, GitHub) = FakeGitHub::start().await;
    let (_first_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir).with_github(client.clone());
    let compose = hello("1.0.0", "");
    github.publish(REPO, "v1.0.0", &[("docker-compose.yml", &compose)]);
    github.publish_at_head(REPO, &[("docker-compose.yml", &compose)]);
    m.add_store_source("acme/hello", &zh()).await.unwrap();

    let (_docker, engine) = FakeDocker::start().await;
    let restarted = manager_with(engine, &dir).with_github(client);
    let store = restarted.store_listing(&zh(), false).await;
    assert_eq!(store.added[0].address, "github:acme/hello");
    assert_eq!(store.added[0].section.plugins[0].id, "app.hello");
}

#[tokio::test]
async fn addresses_that_are_not_a_plugin_or_an_index_are_refused_with_the_reason() {
    let (github, _docker, m, _dir) = manager().await;
    github.publish_at_head("acme/empty", &[("README.md", "你好")]);
    let empty = m.add_store_source("acme/empty", &zh()).await.unwrap_err();
    assert_eq!(empty.kind(), "invalid_input", "{empty}");

    let plain = m
        .add_store_source("http://example.com/index.json", &zh())
        .await
        .unwrap_err();
    assert_eq!(plain.kind(), "invalid_input", "{plain}");

    let compose = hello("1.0.0", "");
    github.publish_at_head(REPO, &[("docker-compose.yml", &compose)]);
    github
        .tags
        .lock()
        .unwrap()
        .insert(REPO.to_owned(), BTreeMap::new());
    let untagged = m.add_store_source(REPO, &zh()).await.unwrap_err();
    assert!(untagged.to_string().contains("没有正式版本"), "{untagged}");

    assert!(
        m.store_listing(&zh(), false).await.added.is_empty(),
        "失败的不写下来"
    );
}

#[tokio::test]
async fn a_plugin_from_a_third_party_index_is_unreviewed_and_only_follows_that_index() {
    let (github, _docker, m, _dir) = manager().await;
    let source = third_party_index(&github, "friend/plugins", REPO, "1.0.0");

    let added = m.add_store_source("friend/plugins", &zh()).await.unwrap();
    assert_eq!(added.kind, SourceKind::Index);
    assert_eq!(added.name.as_deref(), Some("朋友的插件"));
    assert_eq!(added.provider, "github.com/friend/plugins");
    let item = &added.section.plugins[0];
    assert_eq!(item.source, source);
    assert_eq!(item.via_index.as_deref(), Some("github.com/friend/plugins"));

    let detail = m.store_plugin(&source, &zh()).await.unwrap();
    assert_eq!(detail.source.as_deref(), Some(source.as_str()));

    let preview = m.preview_source(&source, &zh()).await.unwrap();
    assert_eq!(preview.trust, PluginTrust::Community);
    assert_eq!(preview.provider.as_deref(), Some("github.com/acme/hello"));
    assert_eq!(
        preview.via_index.as_deref(),
        Some("github.com/friend/plugins")
    );
    m.install_source(&install_request(&preview)).await.unwrap();

    // 仓库打了新 tag，索引没收：不提示。
    let v2 = hello("2.0.0", "");
    github.publish(REPO, "v2.0.0", &[("docker-compose.yml", &v2)]);
    m.check_upgrades_now().await;
    assert!(m.installed_plugin(&id(), &zh()).unwrap().upgrade.is_none());

    third_party_index(&github, "friend/plugins", REPO, "3.0.0");
    m.check_upgrades_now().await;
    let offer = m.installed_plugin(&id(), &zh()).unwrap().upgrade.unwrap();
    assert_eq!(offer.version, "3.0.0");
    let upgrade = m
        .preview_upgrade(&id(), UpgradeTo::Offered, None, &zh())
        .await
        .unwrap();
    assert_eq!(upgrade.source.as_deref(), Some(source.as_str()));
    m.upgrade_source(&id(), &upgrade_request(&upgrade), &super::langs())
        .await
        .unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert_eq!(installed.version, "3.0.0");
    assert_eq!(
        installed.via_index.as_deref(),
        Some("github.com/friend/plugins")
    );

    // 索引删了：插件照常，不再提示，并且说明原因。
    third_party_index(&github, "friend/plugins", REPO, "4.0.0");
    m.remove_store_source(&added.address, &zh()).unwrap();
    m.check_upgrades_now().await;
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert!(installed.upgrade.is_none());
    assert!(
        installed.notices.iter().any(|n| {
            n.text.contains(&super::message(
                "plugin-settings-upgrade-index-removed",
                &[("provider", "github.com/friend/plugins")],
            ))
        }),
        "{:?}",
        installed.notices
    );
}

#[tokio::test]
async fn a_changed_file_in_a_third_party_index_is_refused() {
    let (github, _docker, m, _dir) = manager().await;
    let config = "a: 1\n";
    let compose = hello("1.0.0", "").replace(
        "x-wonton:",
        "configs:\n  c:\n    file: ./config.yaml\nx-wonton:",
    );
    let commit = github.publish(
        REPO,
        "v1.0.0",
        &[("docker-compose.yml", &compose), ("config.yaml", config)],
    );
    let mut files = PackageFiles::new();
    files.insert("config.yaml".to_owned(), config.as_bytes().to_vec());
    let good = PluginPackage::with_files(&compose, files, &super::langs()).unwrap();
    let entry = IndexEntry::of(&good, "github:acme/hello", &commit).unwrap();
    // 索引旁边的 blob 被换了，也不会回退到别的内容：对不上 sha256 就不装。
    let blob = format!("blobs/{}", entry.files["config.yaml"]);
    let index = serde_json::json!({"format": 1, "plugins": [entry]}).to_string();
    github.publish_at_head(
        "friend/plugins",
        &[("index.json", &index), (blob.as_str(), "a: 2\n")],
    );
    let added = m.add_store_source("friend/plugins", &zh()).await.unwrap();
    let source = &added.section.plugins[0].source;
    let err = m.preview_source(source, &zh()).await.unwrap_err();
    assert_eq!(err.kind(), "invalid_input", "{err}");
}
