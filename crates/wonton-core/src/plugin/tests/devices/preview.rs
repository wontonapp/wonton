//! 安装前的设备预览：按类列出、系统盘标记，必需位置缺失挡住安装，可选位置不选照样装。

use serde_json::Value;

use super::super::super::gpu::fake_host::FakeHost;

use super::common::*;

#[tokio::test]
async fn preview_lists_devices_with_kind_and_system_marker() {
    let host = device_host();
    let (_docker, m, _dir) = on_host(&host).await;
    let preview = m
        .preview_install(&parse(&plugin("")).unwrap(), &super::langs())
        .await
        .unwrap();
    let devices = preview.devices.clone().expect("有要选的设备");
    assert_eq!(preview.blocked, None, "{preview:?}");
    assert_eq!(devices.len(), 3, "一个串口和两块盘：{devices:?}");
    let serial = devices
        .iter()
        .find(|d| d.kind == wonton_protocol::PluginDeviceKind::Serial)
        .expect("串口项");
    assert!(serial.name.contains("ttyUSB0"), "{}", serial.name);
    assert_eq!(serial.target, "/dev/zigbee");
    assert!(!serial.chosen && !serial.optional);
    let system: Vec<&str> = devices
        .iter()
        .filter(|d| d.system)
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(system.len(), 1, "数据目录所在的分区标成系统盘：{devices:?}");
}

#[tokio::test]
async fn required_devices_block_install_and_optional_ones_stay_out() {
    // 主机上没有串口：必需的串口位置让插件装不了。
    let host = FakeHost::empty();
    let (_docker, m, _dir) = on_host(&host).await;
    let required = plugin("");
    let preview = m
        .preview_install(&parse(&required).unwrap(), &super::langs())
        .await
        .unwrap();
    assert_eq!(
        preview.blocked_category,
        Some(wonton_protocol::BlockedCategory::DeviceUnavailable)
    );
    let err = m
        .install(&required, &granted(), super::langs())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "device_unavailable", "{err}");

    // 串口是可选的位置：不选照样装，服务不拿设备。
    let host = device_host();
    let (docker, m, _dir) = on_host(&host).await;
    let optional = super::package(
        "  zigbee: {image: example/zigbee2mqtt}",
        "  permissions: []\n  optional_permissions:\n    devices.serial:\n      off_loss: {zh: 连不上设备, en: no device}\n  devices:\n    serial:\n      - {service: zigbee, target: /dev/zigbee, optional: true}",
    );
    m.install(&optional, &[], super::langs()).await.unwrap();
    assert_eq!(host_config(&docker, "zigbee")["Devices"], Value::Null);
}
