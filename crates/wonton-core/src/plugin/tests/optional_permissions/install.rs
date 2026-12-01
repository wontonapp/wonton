//! 装上时按选择兑现：不选就不挂 socket、选了就挂上、老 App 的 grant 不按打开算、缺必需项的 grant 和打开非可选项都被拒。

use std::sync::Arc;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::names::container_name;
use super::super::env_of_container;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn installing_without_the_choice_leaves_the_socket_out() {
    let (docker, _m, _dir) = installed(&parsed(&optional()), &[]).await;
    assert!(
        !has_socket(&docker, "agent"),
        "{:?}",
        mounts(&docker, "agent")
    );
    let env = env_of_container(&docker, &container_name("app-test", "web"));
    assert_eq!(env.get("STATE").map(String::as_str), Some("off"));
}

#[tokio::test]
async fn enabling_mounts_the_socket_and_tells_every_service() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    assert!(
        has_socket(&docker, "agent"),
        "{:?}",
        mounts(&docker, "agent")
    );
    let env = env_of_container(&docker, &container_name("app-test", "web"));
    assert_eq!(env.get("STATE").map(String::as_str), Some("1"));
    let _ = m;
}

#[tokio::test]
async fn a_grant_that_still_carries_the_optional_one_does_not_switch_it_on() {
    let (docker, _m, _dir) = installed(&parsed(&optional()), &[]).await;
    assert!(!has_socket(&docker, "agent"));
}

#[tokio::test]
async fn a_rejected_grant_missing_a_required_permission_is_refused() {
    let compose = app("owner.identity", OFF_LOSS);
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir));
    let err = m
        .install_user_enabled(
            parsed(&compose),
            &[],
            &[],
            false,
            &[],
            Default::default(),
            super::langs(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "permission_denied", "{err}");
    assert!(docker.containers().is_empty());
}

#[tokio::test]
async fn enabling_a_permission_that_is_not_optional_is_refused() {
    let compose = app("owner.identity", OFF_LOSS);
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir));
    let err = m
        .install_user_enabled(
            parsed(&compose),
            &granted(&compose),
            &opened("owner.identity"),
            false,
            &[],
            Default::default(),
            super::langs(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "invalid_input", "{err}");
    let _ = docker;
}
