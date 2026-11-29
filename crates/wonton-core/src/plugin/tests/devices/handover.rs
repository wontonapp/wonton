//! 选中的设备交给容器时的样子：串口读写、硬盘只读加 SYS_RAWIO、USB 走设备组，一起挂只读的 /run/udev；没选盘就不挂。

use std::os::unix::fs::MetadataExt;

use serde_json::{Value, json};

use super::super::super::manifest::Permission;

use super::common::*;

#[tokio::test]
async fn chosen_devices_are_handed_over_read_only_with_their_group_and_udev() {
    let host = device_host();
    let (docker, m, _dir) = on_host(&host).await;
    let id = |path: &str| format!("serial:0:/dev/serial/by-id/{path}");
    let devices = vec![
        id("usb-FTDI-if00-port0"),
        "disk:/dev/disk/by-id/ata-Samsung_SSD".to_owned(),
    ];
    m.install_with_devices(&plugin(""), &granted(), &devices, super::langs())
        .await
        .unwrap();
    let gid = std::fs::metadata(host.dev().join("tty/ttyUSB0"))
        .unwrap()
        .gid()
        .to_string();

    let zigbee = host_config(&docker, "zigbee");
    assert_eq!(
        zigbee["Devices"],
        json!([{
            "PathOnHost": "/dev/serial/by-id/usb-FTDI-if00-port0",
            "PathInContainer": "/dev/zigbee",
            "CgroupPermissions": "rwm",
        }])
    );
    assert_eq!(zigbee["GroupAdd"], json!([gid]));
    // 拿到设备、USB 的服务挂 /run/udev，别的服务不挂。
    let mounts = zigbee["Mounts"].as_array().unwrap();
    assert!(mounts.iter().any(|mount| {
        mount["Target"] == "/run/udev"
            && mount["Source"] == "/run/udev"
            && mount["ReadOnly"] == true
    }));

    let smart = host_config(&docker, "smart");
    assert_eq!(
        smart["Devices"],
        json!([{
            "PathOnHost": "/dev/disk/by-id/ata-Samsung_SSD",
            "PathInContainer": "/dev/sda",
            "CgroupPermissions": "r",
        }])
    );
    assert_eq!(smart["CapAdd"], json!(["SYS_RAWIO"]));
    assert!(
        smart["Mounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|mount| mount["Target"] == "/run/udev" && mount["ReadOnly"] == true)
    );

    let scan = host_config(&docker, "scan");
    assert_eq!(scan["DeviceCgroupRules"], json!(["c 189:* rwm"]));
    assert!(
        scan["Mounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["Source"] == "/dev/bus/usb" && m["ReadOnly"] == true)
    );
}

#[tokio::test]
async fn no_disk_choice_means_no_disk_mapping_or_rawio_even_when_compose_requests_it() {
    let host = device_host();
    let (docker, manager, _dir) = on_host(&host).await;
    let source = super::package(
        "  smart:\n    image: example/scrutiny\n    cap_add: [SYS_RAWIO]",
        "  permissions: [devices.disk]\n  devices:\n    disk:\n      - {service: smart}",
    );
    manager
        .install(&source, &[Permission::DevicesDisk], super::langs())
        .await
        .unwrap();
    let config = host_config(&docker, "smart");
    assert_eq!(config["Devices"], Value::Null);
    assert_eq!(config["CapAdd"], Value::Null);
    assert!(
        !config["Mounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|mount| mount["Target"] == "/run/udev")
    );
}
