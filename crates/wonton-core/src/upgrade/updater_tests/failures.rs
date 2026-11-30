//! 拉不到镜像、`init` 拒绝：还没动主机的东西，失败并写明哪个镜像、什么原因；`init` 拒绝时回滚。

use wonton_protocol::CoreUpgradeFailure as Failure;

use super::super::fake_host::{NEW, OLD};
use super::super::state::Outcome;
use super::common::*;

#[tokio::test]
async fn an_image_that_cannot_be_pulled_fails_without_touching_anything() {
    let s = scene();
    {
        let mut world = s.host.world();
        world.images.remove("tuwunel:1");
        world
            .pull_errors
            .insert("tuwunel:1".to_owned(), "连不上仓库".to_owned());
    }
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::Failed));
    let problem = end.problem.unwrap();
    assert_eq!(problem.reason, Failure::RegistryUnavailable);
    assert!(
        problem.message.contains("tuwunel:1"),
        "要写明拉不到哪个镜像：{}",
        problem.message
    );
    assert_eq!(s.env_image(), OLD);
    assert!(!s.host.did("stop wonton-core"));
    assert!(!s.backup_dir().exists());
}

/// `init` 拒绝（比如要先升到某个版本）时还没开始迁移，可以回滚，原因写在结果里。
#[tokio::test]
async fn a_refused_init_is_rolled_back_with_its_reason() {
    let s = scene();
    s.host
        .world()
        .init_errors
        .insert(NEW.to_owned(), "要先升到 0.15".to_owned());
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RolledBack));
    let problem = end.problem.unwrap();
    assert_eq!(problem.reason, Failure::InitFailed);
    assert!(
        problem.message.contains("要先升到 0.15"),
        "{}",
        problem.message
    );
    assert_eq!(s.env_image(), OLD);
}
