//! 安装来源：固定在某个 digest 上，或者不是 core 专项安装的，说清楚，且不能升级。

use wonton_protocol::CoreUpgradeCheck;

use super::super::service::{UpgradeConfig, UpgradeError, Upgrades};
use super::common::*;

#[tokio::test]
async fn a_pinned_or_informal_install_says_so_and_cannot_upgrade() {
    let s = scene();
    let pinned = UpgradeConfig {
        source: Some("reg/core@sha256:old".to_owned()),
        ..config(&s.layout)
    };
    let pinned = Upgrades::new(pinned, s.host.clone());
    assert_eq!(
        pinned.status(&langs()).await.unwrap().check,
        CoreUpgradeCheck::Pinned
    );

    for informal in [
        UpgradeConfig {
            source: None,
            ..config(&s.layout)
        },
        UpgradeConfig {
            install_dir: None,
            ..config(&s.layout)
        },
        UpgradeConfig {
            has_instance: true,
            ..config(&s.layout)
        },
    ] {
        let informal = Upgrades::new(informal, s.host.clone());
        assert_eq!(
            informal.status(&langs()).await.unwrap().check,
            CoreUpgradeCheck::NotInstalled
        );
        assert!(matches!(
            informal.start("sha256:new", &langs()).await,
            Err(UpgradeError::NotReady(_))
        ));
    }
}
