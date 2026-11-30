//! 新版本健康检查不过、起来就崩、回滚目标标签又被别处挪走：都退回旧版本，写回备份，失败如实上报。

use wonton_protocol::CoreUpgradeFailure as Failure;

use super::super::backup;
use super::super::fake_host::{NEW, OLD};
use super::super::state::Outcome;
use super::common::*;

#[tokio::test]
async fn a_new_version_that_fails_its_health_check_is_rolled_back() {
    let s = scene();
    s.host.world().unhealthy.insert(NEW.to_owned());
    s.host.world().stall_at = Some(format!("up {NEW}"));
    s.run_until_killed().await;
    s.write_during_upgrade();
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RolledBack));
    assert_eq!(end.problem.unwrap().reason, Failure::Unhealthy);
    assert_eq!(s.env_image(), OLD);
    assert_eq!(s.host.core_image(), OLD);
    // 回滚写回的是备份里的 compose 文件和配置，不是只改 .env。
    assert_eq!(s.compose(), "compose of old");
    assert_eq!(devices(&s), "paired before");
}
#[tokio::test]
async fn a_failed_rollback_reports_both_reasons_and_keeps_the_backup() {
    let s = scene();
    {
        let mut world = s.host.world();
        world.unhealthy.insert(NEW.to_owned());
        world.up_error = Some("旧版本也起不来".to_owned());
    }
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RollbackFailed));
    let message = end.problem.unwrap().message;
    // 两条原因都在：回滚时的失败（起不回旧版本），和当初触发回滚的失败。文字由目录出，
    // 这两条是假主机给的原始错误（数据），断言它们被带上。
    assert!(message.contains("旧版本也起不来"), "{message}");
    assert!(
        message.contains("服务 core 不健康"),
        "要带上回滚的起因：{message}"
    );
    assert!(backup::deletable(&s.layout).unwrap().0.is_empty());
}

/// 回滚目标是个渠道标签、标签又已经被别处拉到别的镜像时：容器跑的不是原来那一版，不能报回滚成功（#669）。
#[tokio::test]
async fn a_rollback_to_a_tag_that_moved_reports_the_wrong_image() {
    let s = tagged_scene();
    {
        let mut world = s.host.world();
        world.unhealthy.insert(NEW.to_owned());
        let moved = world.images.get(NEW).cloned().unwrap();
        world.images.insert(TAG.to_owned(), moved);
    }
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RollbackFailed));
    let message = end.problem.unwrap().message;
    assert!(message.contains("id-0.1.0"), "要写明期望的镜像：{message}");
    assert!(message.contains("id-0.2.0"), "要写明实际的镜像：{message}");
}

#[tokio::test]
async fn a_crash_while_being_observed_is_rolled_back() {
    let s = scene();
    s.host.world().crashes.insert(NEW.to_owned());
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RolledBack));
    assert_eq!(end.problem.unwrap().reason, Failure::Crashed);
    assert_eq!(s.host.core_image(), OLD);
}
