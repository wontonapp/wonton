//! 发起升级：从正在运行的镜像起升级器；主人确认过的才装，起不来的算失败，可以再来。

use wonton_protocol::{CoreUpgradePhase as Phase, CoreUpgradeRunState};

use super::super::fake_host::NEW;
use super::common::*;

#[tokio::test]
async fn starting_launches_the_updater_from_the_running_image() {
    let s = scene();
    s.ready().await;
    let status = s.upgrades.start("sha256:new", &langs()).await.unwrap();

    let run = status.run.unwrap();
    assert_eq!(run.to.digest, "sha256:new");
    assert_eq!(run.from.digest.as_deref(), Some("sha256:old"));
    assert_eq!(
        s.state().from.image_id.as_deref(),
        Some("id-core"),
        "回滚要认得出升级前跑的是哪个镜像"
    );
    assert!(matches!(
        run.state,
        CoreUpgradeRunState::InProgress {
            phase: Phase::Pulling,
            ..
        }
    ));

    let spec = s.host.world().updater_spec.clone().unwrap();
    assert_eq!(spec.image_id, "id-core", "回滚的逻辑来自已知能用的旧版本");
    assert_eq!(spec.cmd[0], "updater");
    assert_eq!(s.state().to.image, NEW);
    assert!(!s.frozen(), "还在拉镜像，什么都没动");
}

/// 主人确认的就是装上的：digest 变了要重新确认。
#[tokio::test]
async fn starting_refuses_anything_but_what_was_confirmed() {
    let s = scene();
    let refused = s.upgrades.start("sha256:new", &langs()).await.unwrap_err();
    assert_eq!(refused.kind(), "not_ready");

    s.ready().await;
    let refused = s
        .upgrades
        .start("sha256:other", &langs())
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), "changed");

    s.upgrades.start("sha256:new", &langs()).await.unwrap();
    let refused = s.upgrades.start("sha256:new", &langs()).await.unwrap_err();
    assert_eq!(refused.kind(), "busy");
}

#[tokio::test]
async fn an_updater_that_cannot_start_ends_as_failed_with_nothing_touched() {
    let s = scene();
    s.ready().await;
    s.host.world().updater_start_error = Some("Docker 拒绝".to_owned());
    let status = s.upgrades.start("sha256:new", &langs()).await.unwrap();
    assert!(matches!(
        status.run.unwrap().state,
        CoreUpgradeRunState::Failed { .. }
    ));
    // 可以再发起一次。
    s.host.world().updater_start_error = None;
    s.upgrades.start("sha256:new", &langs()).await.unwrap();
}
