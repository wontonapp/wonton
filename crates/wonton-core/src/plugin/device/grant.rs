//! 从选择和生效权限算出交给各服务的设备，并给盘定容器里的目标路径。

use super::super::manifest::{DeviceClass, ManifestDevices, Permission};
use super::model::{Candidate, DeviceGrant, GrantedDevice, Selection};

/// 选择绑定盘的类型，避免 by-id 在确认后改指 NVMe 时把 SATA 确认变成 SYS_ADMIN 授权。
pub(crate) fn disk_id(candidate: &Candidate) -> String {
    let kind = if candidate.node.starts_with("nvme") {
        "nvme:"
    } else {
        ""
    };
    format!("disk:{kind}{}", candidate.host_path)
}

/// 按选择、清单和生效权限算出交给各服务的设备：可选权限关着的类不交。
pub fn grant(
    devices: &ManifestDevices,
    selection: &Selection,
    granted: &[Permission],
    udev: bool,
    nvme_confirmed: bool,
) -> DeviceGrant {
    let mut grant = DeviceGrant {
        udev,
        ..Default::default()
    };
    let serial_on = granted.contains(&Permission::DevicesSerial);
    let disks_on = granted.contains(&Permission::DevicesDisk);
    for slot in devices.serial.iter().filter(|_| serial_on) {
        let Some(candidate) = selection.serial.get(&slot.service) else {
            continue;
        };
        let Some(target) = &slot.target else {
            continue;
        };
        grant
            .services
            .entry(slot.service.clone())
            .or_default()
            .push(GrantedDevice {
                class: DeviceClass::Serial,
                source: candidate.host_path.clone(),
                target: target.clone(),
                gid: candidate.gid,
                nvme_admin: false,
                system: false,
            });
    }
    if disks_on && !selection.disks.is_empty() {
        for slot in &devices.disk {
            let devices = grant.services.entry(slot.service.clone()).or_default();
            for (index, disk) in selection.disks.iter().enumerate() {
                let nvme = disk.node.starts_with("nvme");
                devices.push(GrantedDevice {
                    class: DeviceClass::Disk,
                    source: disk.host_path.clone(),
                    target: disk_target(index, nvme),
                    gid: disk.gid,
                    system: disk.system,
                    nvme_admin: nvme && nvme_confirmed,
                });
                if nvme {
                    // NVMe 的管理命令走控制器，SMART 要它。
                    devices.push(GrantedDevice {
                        class: DeviceClass::Disk,
                        source: format!("/dev/{}", controller_name(&disk.node)),
                        target: controller_target(index),
                        gid: disk.gid,
                        system: disk.system,
                        nvme_admin: false,
                    });
                }
            }
        }
    }
    grant
}

pub(super) fn disk_target(index: usize, nvme: bool) -> String {
    if nvme {
        format!("/dev/nvme{index}n1")
    } else {
        let mut path = String::with_capacity(7 + std::mem::size_of::<usize>() * 2);
        path.push_str("/dev/sd");
        let mut number = index;
        loop {
            path.insert(7, char::from(b'a' + (number % 26) as u8));
            if number < 26 {
                break;
            }
            number = number / 26 - 1;
        }
        path
    }
}

fn controller_target(index: usize) -> String {
    format!("/dev/nvme{index}")
}

/// NVMe 命名空间块设备（`nvme0n1`）的控制器（`nvme0`）。
fn controller_name(node: &str) -> &str {
    node.rsplit_once('n')
        .map_or(node, |(controller, _)| controller)
}
