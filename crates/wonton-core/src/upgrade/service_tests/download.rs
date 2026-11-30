//! 预下载：后台下载留 5 GB 余量，主人手动下载只按镜像大小加余量看；失败带原因，只留一个下载好的版本。

use wonton_protocol::{CoreUpgradeCheck, CoreUpgradeFailure as Failure};

use super::super::LABEL_VERSION;
use super::super::fake_host::{NEW, OLD};
use super::super::host::ImageInfo;
use super::common::*;

/// 后台自动下载：剩不到 5 GB 就不下载；主人手动下载按镜像大小加余量看。
#[tokio::test]
async fn automatic_downloads_keep_5_gb_free_but_manual_ones_only_need_room_for_the_image() {
    let s = scene();
    {
        let mut world = s.host.world();
        world.images.remove(NEW);
        world.free = 4_000_000_000;
        world.pullable.insert(NEW.to_owned(), ImageInfo::default());
    }
    s.upgrades.check_now(false).await;
    let CoreUpgradeCheck::DownloadFailed { digest, problem } =
        s.upgrades.status(&langs()).await.unwrap().check
    else {
        panic!();
    };
    assert_eq!(digest, "sha256:new");
    assert_eq!(problem.reason, Failure::NoSpace);
    assert!(!s.host.did(&format!("pull {NEW}")));

    s.upgrades.check_now(true).await;
    assert!(s.host.did(&format!("pull {NEW}")));
    assert!(matches!(
        s.upgrades.status(&langs()).await.unwrap().check,
        CoreUpgradeCheck::Ready { .. }
    ));

    let s = scene();
    {
        let mut world = s.host.world();
        world.images.remove(NEW);
        world.free = 100; // 当前镜像 100 字节，加余量放不下。
    }
    s.upgrades.check_now(true).await;
    let CoreUpgradeCheck::DownloadFailed { problem, .. } =
        s.upgrades.status(&langs()).await.unwrap().check
    else {
        panic!();
    };
    assert_eq!(problem.reason, Failure::NoSpace);
}

#[tokio::test]
async fn a_download_failure_is_shown_with_its_reason() {
    let s = scene();
    {
        let mut world = s.host.world();
        world.images.remove(NEW);
        world
            .pull_errors
            .insert(NEW.to_owned(), "连不上仓库".to_owned());
    }
    s.upgrades.check_now(false).await;
    let CoreUpgradeCheck::DownloadFailed { problem, .. } =
        s.upgrades.status(&langs()).await.unwrap().check
    else {
        panic!();
    };
    assert_eq!(problem.reason, Failure::RegistryUnavailable);
    assert!(
        problem.message.contains("连不上仓库"),
        "{}",
        problem.message
    );
}

/// 拉到更新的版本就删掉之前预下载的；不删正在运行的。
#[tokio::test]
async fn only_one_downloaded_version_is_kept() {
    let s = scene();
    s.ready().await;
    let newer = "reg/core@sha256:newer";
    {
        let mut world = s.host.world();
        world
            .registry
            .insert(SOURCE.to_owned(), "sha256:newer".to_owned());
        let mut info = ImageInfo::default();
        info.labels
            .insert(LABEL_VERSION.to_owned(), "0.3.0".to_owned());
        world.pullable.insert(newer.to_owned(), info);
    }
    s.upgrades.check_now(false).await;
    assert!(s.host.did(&format!("remove-image {NEW}")));
    assert!(!s.host.did(&format!("remove-image {OLD}")));
}
