//! 磁盘不够：如实失败、什么都不删；旧备份能腾出空间时算作可用空间，够了才删。

use std::fs;

use wonton_protocol::CoreUpgradeFailure as Failure;

use super::super::backup;
use super::super::fake_host::OLD;
use super::super::state::Outcome;
use super::common::*;

/// 磁盘不够时如实报告，什么都不删，也不停服务。
#[tokio::test]
async fn too_little_disk_fails_and_deletes_nothing() {
    let s = scene();
    let old = backup::create_dir(&s.layout, "sha256:older", "u0").unwrap();
    fs::write(old.join("data"), "x").unwrap();
    s.host.world().free = 0;
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::Failed));
    assert_eq!(end.problem.unwrap().reason, Failure::NoSpace);
    assert!(old.join("data").exists());
    assert!(!s.host.did("stop wonton-core"));
    assert_eq!(s.env_image(), OLD);
}

/// 旧备份能腾出空间时算作可用空间：够了才删。
#[tokio::test]
async fn old_backups_count_as_free_space() {
    let s = scene();
    let old = backup::create_dir(&s.layout, "sha256:older", "u0").unwrap();
    fs::write(old.join("data"), vec![0u8; 100_000]).unwrap();
    s.host.world().free = 0;
    s.run().await;

    assert_eq!(s.state().result, Some(Outcome::Completed));
    assert!(!old.exists());
}
