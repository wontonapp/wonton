//! 升级与卸载：不带新选择时沿用记下的设备、卸载释放记录；选中的盘不在了，升级拒绝且不丢其他选择。

use serde_json::json;

use super::super::super::UpgradeSwitches;

use super::common::*;

#[tokio::test]
async fn upgrades_keep_the_chosen_devices_and_uninstall_releases_them() {
    let host = device_host();
    let (docker, m, _dir) = on_host(&host).await;
    let devices = vec![
        "serial:0:/dev/serial/by-id/usb-FTDI-if00-port0".to_owned(),
        "disk:/dev/disk/by-id/ata-Samsung_SSD".to_owned(),
    ];
    m.install_with_devices(&plugin(""), &granted(), &devices, super::langs())
        .await
        .unwrap();
    let record = m
        .store
        .load(&super::super::super::manifest::PluginId::parse("app.test").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.devices.len(), 2);
    let entry_label = record.entry_label.expect("安装后应保存入口标签");

    // 新版本没改设备写法：升级不带选择，沿用记下的那一个。
    let next = plugin("").replace("version: 1.0.0", "version: 1.1.0");
    m.upgrade_checked(
        parse(&next).unwrap(),
        &granted(),
        &UpgradeSwitches::Requested(Vec::new()),
        false,
        &[],
        &[],
        Default::default(),
    )
    .await
    .unwrap();
    let record = m
        .store
        .load(&super::super::super::manifest::PluginId::parse("app.test").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.entry_label.as_deref(), Some(entry_label.as_str()));
    assert!(
        record
            .devices
            .iter()
            .any(|device| device.source == "/dev/serial/by-id/usb-FTDI-if00-port0")
    );
    assert!(
        record
            .devices
            .iter()
            .any(|device| device.source == "/dev/disk/by-id/ata-Samsung_SSD")
    );
    assert_eq!(
        host_config(&docker, "smart")["Devices"][0]["CgroupPermissions"],
        "r"
    );
    assert_eq!(
        host_config(&docker, "zigbee")["Devices"],
        json!([{
            "PathOnHost": "/dev/serial/by-id/usb-FTDI-if00-port0",
            "PathInContainer": "/dev/zigbee",
            "CgroupPermissions": "rwm",
        }])
    );

    // 卸载：记录随之删掉，设备也就释放了。
    m.uninstall(
        &super::super::super::manifest::PluginId::parse("app.test").unwrap(),
        false,
        &super::langs(),
    )
    .await
    .unwrap();
    assert!(
        m.store
            .load(&super::super::super::manifest::PluginId::parse("app.test").unwrap())
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn missing_selected_disk_prevents_upgrade_without_discarding_other_choices() {
    let host = device_host();
    let (docker, manager, _dir) = on_host(&host).await;
    let choices = vec![
        "serial:0:/dev/serial/by-id/usb-FTDI-if00-port0".to_owned(),
        "disk:/dev/disk/by-id/ata-WDC_WD10".to_owned(),
        "disk:/dev/disk/by-id/ata-Samsung_SSD".to_owned(),
    ];
    manager
        .install_with_devices(&plugin(""), &granted(), &choices, super::langs())
        .await
        .unwrap();
    std::fs::remove_file(host.dev().join("disk/by-id/ata-Samsung_SSD")).unwrap();
    let before = docker.writes();
    let error = manager
        .upgrade_checked(
            parse(&plugin("").replace("version: 1.0.0", "version: 1.1.0")).unwrap(),
            &granted(),
            &UpgradeSwitches::Requested(Vec::new()),
            false,
            &[],
            &[],
            Default::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "device_unavailable");
    assert_eq!(docker.writes(), before, "旧版本的容器不动");
    let record = manager
        .store
        .load(&super::super::super::manifest::PluginId::parse("app.test").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.devices.len(), 3);
    assert_eq!(record.version, "1.0.0");
}
