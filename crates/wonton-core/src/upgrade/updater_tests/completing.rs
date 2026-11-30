//! 健康的新版本走完整个升级并收尾：换镜像、留备份、观察满 3 分钟；结束后只留这一次的备份，自己停掉重启。
//! 开机看到已结束的状态就直接停下。

use super::super::backup;
use super::super::fake_host::{NEW, OLD};
use super::super::state::{self, Outcome};
use super::common::*;

#[tokio::test]
async fn a_healthy_new_version_completes() {
    let s = scene();
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::Completed));
    assert_eq!(end.problem, None);
    assert_eq!(s.env_image(), NEW);
    assert_eq!(s.host.core_image(), NEW);
    assert_eq!(s.compose(), format!("compose of {NEW}"));
    assert!(end.rollback_images.contains(&OLD.to_owned()));
    // 手动退回要用。
    assert!(s.backup_dir().join("core/devices.json").exists());
    assert!(s.backup_dir().join("install/.env").exists());
    // 做完把自己的策略改成 no，下次不再被拉起来。
    assert_eq!(
        s.host.log().last().unwrap(),
        "disable-restart wonton-updater"
    );

    // 顺序：先备份，再改 .env 和执行 init，新核心起来之前旧核心是停着的。
    let log = s.host.log();
    let at = |op: &str| {
        log.iter()
            .position(|l| l == op)
            .unwrap_or_else(|| panic!("没有 {op}：{log:?}"))
    };
    assert!(at("stop wonton-core") < at(&format!("run wonton-updater-init {NEW}")));
    assert!(at(&format!("run wonton-updater-init {NEW}")) < at(&format!("up {NEW}")));
}

/// 观察 3 分钟：上限里的 18 分钟不会把健康的升级截断，也不会提前结束。
#[tokio::test]
async fn a_new_version_is_observed_for_the_whole_period() {
    let s = scene();
    let before = s.host.now.load(std::sync::atomic::Ordering::SeqCst);
    s.run().await;
    let after = s.host.now.load(std::sync::atomic::Ordering::SeqCst);
    assert!(after - before >= 180, "只观察了 {} 秒", after - before);
}

/// `completed` 后只留这一次的备份，之前留着的也不用了；上一次的回滚镜像可以删了。
#[tokio::test]
async fn completing_cleans_up_what_is_no_longer_needed() {
    let s = scene();
    let kept = backup::create_dir(&s.layout, "sha256:older", "u0").unwrap();
    backup::mark_keep(&kept).unwrap();
    let mut fresh = s.state();
    fresh.stale_images = vec![
        "reg/core@sha256:older".to_owned(),
        OLD.to_owned(),
        "tuwunel:1".to_owned(),
    ];
    state::save(&s.layout.state_path(), &fresh, &langs()).unwrap();

    s.run().await;

    assert_eq!(s.state().result, Some(Outcome::Completed));
    assert!(!kept.exists());
    assert!(s.backup_dir().exists());
    assert!(s.host.did("remove-image reg/core@sha256:older"));
    assert!(!s.host.did(&format!("remove-image {OLD}")), "回滚要用");
    assert!(!s.host.did("remove-image tuwunel:1"), "正在用");
}

/// 升级器启动后发现状态已结束：把重启策略改成 `no`，退出。
#[tokio::test]
async fn an_updater_that_finds_a_finished_state_just_stops_restarting() {
    let s = scene();
    let mut ended = s.state();
    ended.result = Some(Outcome::Completed);
    state::save(&s.layout.state_path(), &ended, &langs()).unwrap();
    s.run().await;
    assert_eq!(s.host.log(), vec!["disable-restart wonton-updater"]);
    assert_eq!(s.env_image(), OLD);
}
