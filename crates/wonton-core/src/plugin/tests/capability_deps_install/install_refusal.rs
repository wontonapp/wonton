//! 缺少必需能力时拒绝安装，不留容器、写入和安装目录。

use super::super::super::fake_docker::FakeDocker;
use super::super::langs;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn a_missing_required_capability_refuses_installation_without_resources() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir);
    let error = manager
        .install(&consumer("requires", "x-acme.search"), &[], langs())
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "conflict");
    let failed = manager.installed_plugin(&id("app.test"), &langs()).unwrap();
    assert_eq!(
        serde_json::to_value(failed).unwrap()["install_failure"]["kind"],
        "conflict"
    );
    assert!(docker.writes().is_empty());
    assert!(docker.execs().is_empty());
    assert!(!dir.path().join("apps").join("app-test").exists());
}
