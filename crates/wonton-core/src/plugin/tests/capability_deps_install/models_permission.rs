//! `models` 权限继续走专用链路，能力使用方迁移不影响它。

use super::super::super::PluginStatus;

use super::super::super::names::container_name;
use super::super::lan::{granted, office, on};
use super::super::{langs, package};

/// `models` 权限继续走专用链路，能力使用方迁移不在本次范围内。
#[tokio::test]
async fn models_permission_still_installs() {
    let (docker, m, _detected, _dir) = on(office()).await;
    let compose = package("  web:\n    image: nginx", "  permissions: [models]");
    let installed = m
        .install(&compose, &granted(&compose), langs())
        .await
        .unwrap();
    assert_eq!(installed.id.as_str(), "app.test");
    assert!(matches!(installed.status, PluginStatus::Running));
    assert_eq!(
        docker.created(&container_name("app-test", "web")).unwrap()["Image"],
        "nginx"
    );
}
