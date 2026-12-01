//! 升级预览：请求里新开的普通可选项按申请算进权限行，没提交的请求按记录算。

use super::*;

/// 升级请求里新开的普通可选权限要出现在升级预览的权限行里（确认卡按它写）；
/// 还没提交请求的预览仍按记录里开着的算。
#[tokio::test]
async fn upgrade_preview_lists_the_newly_enabled_optional() {
    let h = Harness::start(None).await;
    let id = crate::plugin::PluginId::parse("app.echo").unwrap();
    h.manager
        .install(&optional_socket_compose("0.1.0"), &[], Languages::default())
        .await
        .unwrap();
    let package = crate::plugin::PluginPackage::parse(
        &optional_socket_compose("0.2.0"),
        &Languages::default(),
    )
    .unwrap();
    let preview = h
        .manager
        .preview_upgrade(
            &id,
            crate::plugin::UpgradeTo::Upload(Box::new(package.clone())),
            Some(&["docker.socket".to_owned()]),
            &Languages::default(),
        )
        .await
        .unwrap();
    let line = preview
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(line.enabled, "请求打开的可选项在预览里是开着的");
    assert!(line.added, "这次升级新开的就是新申请的");
    let preview = h
        .manager
        .preview_upgrade(
            &id,
            crate::plugin::UpgradeTo::Upload(Box::new(package)),
            None,
            &Languages::default(),
        )
        .await
        .unwrap();
    let line = preview
        .permissions
        .iter()
        .find(|line| line.permission == "docker.socket")
        .unwrap();
    assert!(!line.enabled, "没提交请求的预览按记录算，可选项还是关着");
}

/// 不新开任何权限的常规升级：请求把原状态原样带上时，预览和按记录算的一样。
#[tokio::test]
async fn regular_upgrade_preview_matches_the_record() {
    let h = Harness::start(None).await;
    let id = crate::plugin::PluginId::parse("app.echo").unwrap();
    h.manager
        .install(&optional_socket_compose("0.1.0"), &[], Languages::default())
        .await
        .unwrap();
    h.manager
        .set_plugin_permission(
            id.clone(),
            crate::plugin::manifest::Permission::DockerSocket,
            true,
            crate::plugin::store::OpenedBy::Owner,
            Languages::default(),
        )
        .await
        .unwrap();
    let package = crate::plugin::PluginPackage::parse(
        &optional_socket_compose("0.2.0"),
        &Languages::default(),
    )
    .unwrap();
    let requested = h
        .manager
        .preview_upgrade(
            &id,
            crate::plugin::UpgradeTo::Upload(Box::new(package)),
            Some(&["docker.socket".to_owned()]),
            &Languages::default(),
        )
        .await
        .unwrap();
    let record = h
        .manager
        .preview_upgrade(
            &id,
            crate::plugin::UpgradeTo::Upload(Box::new(
                crate::plugin::PluginPackage::parse(
                    &optional_socket_compose("0.2.0"),
                    &Languages::default(),
                )
                .unwrap(),
            )),
            None,
            &Languages::default(),
        )
        .await
        .unwrap();
    assert_eq!(requested.permissions, record.permissions);
}
