//! 预览、列表和详情里，可选项显示成关着并带 off_loss，列表标出运行中的最高可选项。

use std::sync::Arc;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::languages::Languages;
use super::super::super::manifest::Permission;
use super::super::super::store::OpenedBy;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn the_preview_lists_the_option_off_with_its_loss_and_no_block() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine, &dir));
    let preview = m
        .preview_install(&parsed(&optional()), &Languages::default())
        .await
        .unwrap();
    assert_eq!(preview.blocked, None);
    assert_eq!(
        preview.permissions.last().unwrap().permission,
        "docker.socket"
    );
    let line = preview
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(line.optional);
    assert!(!line.enabled);
    assert!(line.off_loss.is_some());
    assert!(!preview.devices.as_ref().is_some_and(|d| d.is_empty()));
}

#[tokio::test]
async fn the_list_marks_a_running_highest_optional_permission() {
    let (_docker, m, _dir) = installed(&parsed(&optional()), &opened("docker.socket")).await;
    let listed = m.installed(&Languages::default()).plugins;
    assert_eq!(listed[0].enabled_root_permissions, ["docker.socket"]);
    m.set_plugin_permission(
        id(),
        Permission::DockerSocket,
        false,
        OpenedBy::Owner,
        super::langs(),
    )
    .await
    .unwrap();
    assert!(
        m.installed(&Languages::default()).plugins[0]
            .enabled_root_permissions
            .is_empty()
    );
}

#[tokio::test]
async fn the_detail_shows_the_switch_state_and_who_opened_it() {
    let (_docker, m, _dir) = installed(&parsed(&optional()), &[]).await;
    let m = &m;
    let detail = m.installed_detail(&id(), &Languages::default()).unwrap();
    let line = detail
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(line.optional && !line.enabled);
    assert!(matches!(
        m.installed(&Languages::default()).plugins[0].status,
        wonton_protocol::PluginState::Running { .. }
    ));
}
