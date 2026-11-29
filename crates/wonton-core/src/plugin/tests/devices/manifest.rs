//! 清单写法：设备类与权限一一对应、串口位置要绝对且不重复、未知服务和手写宿主路径被拒、SYS_RAWIO 随盘给。

use super::super::render_err;

use super::common::*;

#[test]
fn every_class_needs_its_permission_and_the_other_way_round() {
    let bare = super::package("  web: {image: nginx}", "  permissions: [devices.serial]");
    assert!(parse(&bare).unwrap_err().contains(&super::message(
        "plugin-install-device-needs-slots",
        &[("permission", "devices.serial")]
    )));
    let no_permission = super::package(
        "  zigbee: {image: example/zigbee2mqtt}",
        "  permissions: []\n  devices:\n    serial:\n      - {service: zigbee, target: /dev/zigbee}",
    );
    assert!(parse(&no_permission).unwrap_err().contains(&super::message(
        "plugin-install-device-needs-permission",
        &[("class", "serial")]
    )));
    let empty = super::package(
        "  web: {image: nginx}",
        "  permissions: [devices.serial]\n  devices: {}",
    );
    assert!(
        parse(&empty)
            .unwrap_err()
            .contains(&super::message("plugin-install-device-empty", &[]))
    );
}

#[test]
fn serial_slots_need_absolute_unique_targets_and_one_per_service() {
    let cases = [
        (
            "      - {service: zigbee}".to_owned(),
            super::message(
                "plugin-install-device-target-required",
                &[("service", "zigbee")],
            ),
        ),
        (
            "      - {service: zigbee, target: /dev/z}\n      - {service: scan, target: dev/x}"
                .to_owned(),
            super::message(
                "plugin-install-device-target-absolute",
                &[("service", "scan"), ("target", "dev/x")],
            ),
        ),
        (
            "      - {service: zigbee, target: /dev/x}\n      - {service: scan, target: /dev/x}"
                .to_owned(),
            super::message("plugin-install-device-target-twice", &[("target", "/dev/x")]),
        ),
        (
            "      - {service: zigbee, target: /dev/x}\n      - {service: zigbee, target: /dev/y}"
                .to_owned(),
            super::message(
                "plugin-install-device-service-twice",
                &[("class", "serial"), ("service", "zigbee")],
            ),
        ),
        (
            "      - {service: zigbee, target: /dev/x}\n    usb:\n      - {service: scan, target: /dev/usb}"
                .to_owned(),
            super::message(
                "plugin-install-device-target-unused",
                &[
                    ("class", "usb"),
                    ("service", "scan"),
                    ("target", "/dev/usb"),
                ],
            ),
        ),
    ];
    for (slots, expected) in cases {
        let source = super::package(
            "  zigbee: {image: example/zigbee2mqtt}\n  scan: {image: nginx}",
            &format!(
                "  permissions: [devices.serial, devices.usb]\n  devices:\n    serial:\n{slots}"
            ),
        );
        let error = parse(&source).unwrap_err();
        assert!(error.contains(&expected), "{expected}：{error}");
    }
}

#[test]
fn unknown_services_and_unwanted_device_paths_are_rejected() {
    for (class, slot) in [
        ("serial", "{service: nope, target: /dev/x}"),
        ("usb", "{service: nope}"),
        ("disk", "{service: nope}"),
    ] {
        let unknown = super::package(
            "  zigbee: {image: example/zigbee2mqtt}",
            &format!("  permissions: [devices.{class}]\n  devices:\n    {class}:\n      - {slot}"),
        );
        assert!(
            parse(&unknown).unwrap_err().contains("nope"),
            "设备类 {class} 的服务名不存在"
        );
    }
    // 宿主路径仍然不能手写，哪怕有了 devices 一节。
    let path = super::package(
        "  web:\n    image: nginx\n    devices: [/dev/sda:/dev/sda]",
        "  permissions: [devices.serial, devices.disk]\n  devices:\n    serial:\n      - {service: web, target: /dev/x}\n    disk:\n      - {service: web}",
    );
    assert!(render_err(&path).contains("/dev/sda"));
}

#[test]
fn sys_rawio_comes_with_disks_and_needs_no_cap_permission() {
    // 随设备给 SYS_RAWIO：写了 cap_add 也不要求 cap.SYS_RAWIO。
    let source = super::package(
        "  smart:\n    image: example/scrutiny\n    cap_add: [SYS_RAWIO]",
        "  permissions: [devices.disk]\n  devices:\n    disk:\n      - {service: smart}",
    );
    assert!(parse(&source).is_ok(), "{:?}", parse(&source).err());
    // 没有设备类权限时 SYS_RAWIO 仍要 cap.SYS_RAWIO。
    let plain = super::package(
        "  smart:\n    image: example/scrutiny\n    cap_add: [SYS_RAWIO]",
        "  permissions: [network.egress]",
    );
    assert!(render_err(&plain).contains("SYS_RAWIO"));
    // 硬盘不能做成可选。
    let optional = super::package(
        "  smart: {image: example/scrutiny}",
        "  permissions: []\n  optional_permissions:\n    devices.disk:\n      off_loss: {zh: 看不到硬盘健康, en: no disk health}\n  devices:\n    disk:\n      - {service: smart}",
    );
    assert!(parse(&optional).unwrap_err().contains(&super::message(
        "plugin-install-device-disk-not-optional",
        &[]
    )));
}
