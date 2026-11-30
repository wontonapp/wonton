//! 主人随时开关：只重建受影响的容器、重复开关不重建、失败保持原样、记下是谁打开的。

use super::super::super::manifest::Permission;
use super::super::super::names::container_name;
use super::super::super::store::OpenedBy;
use super::common::*;

#[tokio::test]
async fn the_switch_removes_and_brings_back_the_mount_without_touching_other_services() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let before = docker.writes().len();
    let detail = m
        .set_plugin_permission(
            id(),
            Permission::DockerSocket,
            false,
            OpenedBy::Owner,
            super::langs(),
        )
        .await
        .unwrap();
    let line = detail
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(line.optional);
    assert!(!line.enabled);
    assert!(line.opened.is_none());
    assert!(!has_socket(&docker, "agent"));

    let writes = docker.writes()[before..].to_vec();
    let db = container_name("app-test", "db");
    assert!(
        !writes.contains(&format!("DELETE /containers/{db}")),
        "没变的服务重启了：{writes:?}"
    );
    let agent = container_name("app-test", "agent");
    assert!(writes.contains(&format!("DELETE /containers/{agent}")));

    let opened = m
        .set_plugin_permission(
            id(),
            Permission::DockerSocket,
            true,
            OpenedBy::Owner,
            super::langs(),
        )
        .await
        .unwrap();
    let line = opened
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(line.enabled);
    assert!(line.opened.as_ref().unwrap().bot.is_none(), "主人打开的");
    assert!(has_socket(&docker, "agent"));
}

#[tokio::test]
async fn the_switch_is_idempotent_and_rejects_permissions_that_are_not_optional() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let before = docker.writes().len();
    m.set_plugin_permission(
        id(),
        Permission::DockerSocket,
        true,
        OpenedBy::Owner,
        super::langs(),
    )
    .await
    .unwrap();
    assert_eq!(docker.writes().len(), before, "已经开着，不重建");

    let required = app("docker.socket", "");
    let (docker2, m2, _dir2) = installed(&parsed(&required), &[]).await;
    let _ = docker2;
    assert!(matches!(
        m2.set_plugin_permission(
            id(),
            Permission::DockerSocket,
            false,
            OpenedBy::Owner,
            super::langs()
        )
        .await,
        Err(super::super::super::manager::InstallError::Invalid(_))
    ));
}

#[tokio::test]
async fn a_failed_switch_keeps_the_old_state() {
    let (docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    docker.fail_starts(Some("启动失败"));
    let err = m
        .set_plugin_permission(
            id(),
            Permission::DockerSocket,
            false,
            OpenedBy::Owner,
            super::langs(),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("启动失败"), "{err}");
    let record = m.store.load(&id()).unwrap().unwrap();
    assert_eq!(record.enabled_permissions.len(), 1, "记录没有改成关");
    assert!(has_socket(&docker, "agent"), "容器退回开着的样子");
}

#[tokio::test]
async fn a_bot_is_recorded_as_the_opener() {
    let (_docker, m, _dir) = installed(&parsed(&optional()), &[]).await;
    let detail = m
        .set_plugin_permission(
            id(),
            Permission::DockerSocket,
            true,
            OpenedBy::Bot {
                plugin_id: "app.hermes".into(),
                title: "Hermes".into(),
            },
            super::langs(),
        )
        .await
        .unwrap();
    let opened = detail
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap()
        .opened
        .clone()
        .expect("记下了打开的人");
    assert_eq!(opened.bot.unwrap().title, "Hermes");
}
