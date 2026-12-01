//! 老 App 的 grant 把可选项也塞进来：只记必需项，之后主人打开记成这次，不按装的时候算。

use std::sync::Arc;

use super::super::super::UpgradeSwitches;
use super::super::super::fake_docker::FakeDocker;
use super::super::super::manifest::Permission;
use super::super::manager::manager_with;
use super::common::*;

/// 老 App 把可选项也放进 `grant`：装和升级都只把必需项记进 `granted_permissions`（ADR-0057），
/// 可选项不算打开，也不记成授予过。
#[tokio::test]
async fn an_old_app_grant_records_only_the_required_permissions() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir));
    let socket = [Permission::DockerSocket];
    m.install_user_enabled(
        parsed(&optional()),
        &socket,
        &[],
        false,
        &[],
        Default::default(),
        super::langs(),
    )
    .await
    .unwrap();
    let record = m.store.load(&id()).unwrap().unwrap();
    assert!(record.granted_permissions.is_empty());
    assert!(record.enabled_permissions.is_empty());
    let next = parsed(&optional().replace("version: 1.0.0", "version: 1.1.0"));
    m.upgrade_checked(
        next,
        &socket,
        &UpgradeSwitches::Requested(Vec::new()),
        false,
        &[],
        &[],
        Default::default(),
    )
    .await
    .unwrap();
    let record = m.store.load(&id()).unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(record.granted_permissions.is_empty());
    assert!(!has_socket(&docker, "agent"));
}

/// 老 App 写下的记录里 `granted_permissions` 混着可选项（旧清单里它就是可选的，主人关着）：升级时主人打开它，
/// 记的是这次打开，不是装的时候。旧版必需还是可选按旧清单判断，和不带请求的预览同一条规则。
#[tokio::test]
async fn opening_an_option_an_old_app_recorded_as_granted_counts_from_now() {
    let (_docker, m, _dir) = installed(&parsed(&optional()), &[]).await;
    let mut record = m.store.load(&id()).unwrap().unwrap();
    record.granted_permissions = vec![Permission::DockerSocket];
    record.installed_at = 1;
    m.store.save(&record).unwrap();
    let next = parsed(&optional().replace("version: 1.0.0", "version: 1.1.0"));
    m.upgrade_checked(
        next,
        &[],
        &UpgradeSwitches::Requested(opened("docker.socket")),
        false,
        &[],
        &[],
        Default::default(),
    )
    .await
    .unwrap();
    let record = m.store.load(&id()).unwrap().unwrap();
    assert_eq!(record.enabled_permissions, opened("docker.socket"));
}
