//! 升级：旧版必需、新版改成可选，设备沿用记录里的 NVMe 时必须第二张卡。

use super::*;

#[tokio::test]
async fn ask_admin_legacy_nvme_upgrade_needs_two_approvals() {
    let (_host, h, member) = disk_gate_fixture().await;
    let selected = vec!["disk:nvme:/dev/disk/by-id/nvme-test".to_owned()];
    h.manager
        .install_with_devices(
            &disk_compose("0.1.0"),
            &[crate::plugin::manifest::Permission::DevicesDisk],
            &selected,
            Languages::default(),
        )
        .await
        .unwrap();
    let id = crate::plugin::PluginId::parse("app.echo").unwrap();
    let mut record = serde_json::to_value(h.manager.store().load(&id).unwrap().unwrap()).unwrap();
    for device in record["devices"].as_array_mut().unwrap() {
        device.as_object_mut().unwrap().remove("nvme_admin");
    }
    h.manager
        .store()
        .save(&serde_json::from_value(record).unwrap())
        .unwrap();
    let preview = disk_preview(&h, "0.2.0").await;
    for accept in [false, true] {
        let request = json!({"source": preview.source, "digest": preview.digest,
            "grant": ["devices.disk"], "devices": []});
        let before = h.docker.writes();
        let waiting =
            spawn_member_request(&h, member, "/_wonton/api/plugins/app.echo/upgrade", request);
        let first = pending_admin_card(&h).await;
        assert_disk_highest(&first);
        answer_admin_card(&h, &first, "approve").await;
        let second = pending_admin_card(&h).await;
        assert_disk_highest(&second);
        assert_eq!(h.docker.writes(), before);
        answer_admin_card(&h, &second, if accept { "approve" } else { "reject" }).await;
        let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            status,
            if accept {
                StatusCode::OK
            } else {
                StatusCode::FORBIDDEN
            },
            "{body}"
        );
        if !accept {
            assert_eq!(h.docker.writes(), before);
            assert!(
                h.manager
                    .store()
                    .load(&id)
                    .unwrap()
                    .unwrap()
                    .devices
                    .iter()
                    .all(|device| !device.nvme_admin)
            );
        }
    }
    let name = crate::plugin::names::container_name("app-echo", "web");
    assert_eq!(
        h.docker.created(&name).unwrap()["HostConfig"]["CapAdd"],
        json!(["SYS_RAWIO", "SYS_ADMIN"])
    );
    assert!(
        h.manager
            .store()
            .load(&id)
            .unwrap()
            .unwrap()
            .devices
            .iter()
            .any(|device| device.nvme_admin)
    );
}

/// 旧版 `devices.disk` 是必需（升级前已随必需权限授予），新版改成可选：成员升级时打开它、
/// `devices` 留空沿用记录里的 NVMe。生效集和装着的时候不一样，必须出第二张卡，
/// 否则执行就会在预览之外给容器加上 `SYS_ADMIN`。
#[tokio::test]
async fn ask_admin_optional_disk_upgrade_with_kept_nvme_needs_two_approvals() {
    let (_host, h, member) = disk_gate_fixture().await;
    h.manager
        .install_with_devices(
            &disk_compose("0.1.0"),
            &[crate::plugin::manifest::Permission::DevicesDisk],
            &["disk:nvme:/dev/disk/by-id/nvme-test".to_owned()],
            Languages::default(),
        )
        .await
        .unwrap();
    // 必需时代的授予不带 nvme_admin：升级要经第二张卡才加 SYS_ADMIN。
    let id = crate::plugin::PluginId::parse("app.echo").unwrap();
    let mut record = serde_json::to_value(h.manager.store().load(&id).unwrap().unwrap()).unwrap();
    for device in record["devices"].as_array_mut().unwrap() {
        device.as_object_mut().unwrap().remove("nvme_admin");
    }
    h.manager
        .store()
        .save(&serde_json::from_value(record).unwrap())
        .unwrap();
    // #434 起解析时就拒绝"可选且默认关"的 devices.disk，这个变体的包是更早的存量安装发来的，
    // 升级路径不再重新校验清单：在内存里把已解析的清单改成可选来构造它。
    let mut package =
        crate::plugin::PluginPackage::parse(&disk_compose("0.2.0"), &Languages::default()).unwrap();
    package.manifest.permissions.clear();
    package.manifest.optional_permissions.insert(
        crate::plugin::manifest::Permission::DevicesDisk,
        crate::plugin::manifest::OptionalPermission {
            off_loss: std::collections::BTreeMap::from([
                ("zh".to_owned(), "不读硬盘".to_owned()),
                ("en".to_owned(), "No disk access".to_owned()),
            ]),
        },
    );
    let preview = h
        .manager
        .preview_upload(package, &Languages::default())
        .await
        .unwrap();
    let request = json!({"source": preview.source, "digest": preview.digest,
        "grant": [], "enabled_permissions": ["devices.disk"], "devices": []});
    let before = h.docker.writes();
    let waiting =
        spawn_member_request(&h, member, "/_wonton/api/plugins/app.echo/upgrade", request);
    let first = pending_admin_card(&h).await;
    assert_disk_highest(&first);
    answer_admin_card(&h, &first, "approve").await;
    let second = pending_admin_card(&h).await;
    assert_disk_highest(&second);
    assert_eq!(h.docker.writes(), before);
    answer_admin_card(&h, &second, "approve").await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    let name = crate::plugin::names::container_name("app-echo", "web");
    assert_eq!(
        h.docker.created(&name).unwrap()["HostConfig"]["CapAdd"],
        json!(["SYS_RAWIO", "SYS_ADMIN"])
    );
    assert!(
        h.manager
            .store()
            .load(&id)
            .unwrap()
            .unwrap()
            .devices
            .iter()
            .any(|device| device.nvme_admin)
    );
}
