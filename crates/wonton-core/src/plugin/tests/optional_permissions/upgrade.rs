//! 升级沿用记录里的开关：开着的可选项保持开着、新版加的必需项标成 added、新版删掉的可选项撤掉挂载，改必需后按必需记。

use super::super::super::UpgradeSwitches;
use super::super::super::languages::Languages;
use super::super::package;
use super::common::*;

#[tokio::test]
async fn upgrading_keeps_a_kept_option_and_turns_a_new_required_one_into_added() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let next = parsed(
        &package(
            "  web:\n    image: nginx\n  agent:\n    image: example/agent\n    \
             volumes: ['/var/run/docker.sock:/var/run/docker.sock']",
            &format!("{OFF_LOSS}\n  permissions: [owner.identity]"),
        )
        .replace("version: 1.0.0", "version: 1.1.0"),
    );
    let preview = m
        .preview_upgrade(
            &id(),
            super::super::super::upgrade::UpgradeTo::Upload(Box::new(next.clone())),
            None,
            &Languages::default(),
        )
        .await
        .unwrap();
    let socket = preview
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(socket.enabled, "开着的保持开着");
    let identity = preview
        .permissions
        .iter()
        .find(|line| line.permission == "owner.identity")
        .unwrap();
    assert!(identity.added);
    let _ = docker;
}

#[tokio::test]
async fn upgrading_away_the_optional_one_drops_the_mount() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let next = parsed(
        &package(
            "  web:\n    image: nginx\n  agent:\n    image: example/agent",
            "  permissions: []",
        )
        .replace("version: 1.0.0", "version: 1.1.0"),
    );
    m.upgrade_checked(
        next,
        &[],
        &UpgradeSwitches::Requested(Vec::new()),
        false,
        &[],
        &[],
        Default::default(),
    )
    .await
    .unwrap();
    assert!(!has_socket(&docker, "agent"));
    let record = m.store.load(&id()).unwrap().unwrap();
    assert!(record.enabled_permissions.is_empty());
}

/// Agent 的更新卡、静默更新沿用记录里的开关：新版删掉或改成必需的项不能还算“打开的可选项”，否则升级失败。
#[tokio::test]
async fn a_kept_upgrade_drops_an_option_the_new_version_removed() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let next = parsed(
        &package(
            "  web:\n    image: nginx\n  agent:\n    image: example/agent",
            "  permissions: []",
        )
        .replace("version: 1.0.0", "version: 1.1.0"),
    );
    m.upgrade_checked(
        next,
        &[],
        &UpgradeSwitches::Kept,
        false,
        &[],
        &[],
        Default::default(),
    )
    .await
    .unwrap();
    assert!(!has_socket(&docker, "agent"));
    let record = m.store.load(&id()).unwrap().unwrap();
    assert!(record.enabled_permissions.is_empty());
}

#[tokio::test]
async fn a_kept_upgrade_grants_an_option_the_new_version_requires() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let next = parsed(&app("docker.socket", "").replace("version: 1.0.0", "version: 1.1.0"));
    let granted = next.manifest.permissions.clone();
    m.upgrade_checked(
        next,
        &granted,
        &UpgradeSwitches::Kept,
        false,
        &[],
        &[],
        Default::default(),
    )
    .await
    .unwrap();
    assert!(has_socket(&docker, "agent"));
    let record = m.store.load(&id()).unwrap().unwrap();
    assert!(record.enabled_permissions.is_empty());
    assert_eq!(record.granted_permissions, granted);
}
