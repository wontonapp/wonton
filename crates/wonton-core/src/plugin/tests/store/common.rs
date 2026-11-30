//! 各行为子模块共用的夹具：造一份官方索引、假 GitHub 和 Docker、起好的管理器。

use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::storefront::StoreConfig;
use super::super::super::storefront::index::IndexEntry;
use super::super::super::{PluginManager, PluginPackage};
pub(super) use super::super::github::{ICON, compose, release, zh};

use super::super::github::FakeGitHub;
use super::super::manager::manager_with;

/// 在 `dir` 里放一份官方索引：`acme/hello` 的 1.0.0 版，文件按 sha256 放在 `blobs/` 下（同 `plugin index-entry`）。
pub(crate) fn write_index(dir: &Path, compose: &str, icon: &str) {
    write_index_source(dir, compose, icon, "github:acme/hello", &"c".repeat(40));
}

pub(crate) fn write_index_source(
    dir: &Path,
    compose: &str,
    icon: &str,
    source: &str,
    commit: &str,
) {
    let files = [("icon.svg".to_owned(), icon.as_bytes().to_vec())].into();
    let package = PluginPackage::with_files(compose, files, &super::langs()).unwrap();
    let entry = IndexEntry::of(&package, source, commit).unwrap();
    entry.write_to(dir, &package).unwrap();
}

pub(crate) struct Bed {
    pub(crate) m: Arc<PluginManager>,
    pub(crate) github: FakeGitHub,
    pub(crate) _dir: tempfile::TempDir,
}

pub(crate) async fn bed(index: &Path, community: bool) -> Bed {
    let (github, client) = FakeGitHub::start().await;
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let config = StoreConfig {
        index_dir: Some(index.to_owned()),
        community,
    };
    let m = manager_with(engine, &dir)
        .with_github(client)
        .with_store(config);
    Bed {
        m: Arc::new(m),
        github,
        _dir: dir,
    }
}

/// 用 GitHub 上的官方索引的核心：`data` 就是它的数据目录，换个管理器算重启。
pub(crate) async fn online(data: &tempfile::TempDir) -> (FakeGitHub, PluginManager) {
    let (github, client) = FakeGitHub::start().await;
    let (_docker, engine) = FakeDocker::start().await;
    let config = StoreConfig {
        index_dir: None,
        community: false,
    };
    let m = manager_with(engine, data)
        .with_github(client)
        .with_store(config);
    (github, m)
}

pub(crate) fn index_json(compose: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    write_index(dir.path(), compose, ICON);
    fs::read(dir.path().join("index.json")).unwrap()
}
