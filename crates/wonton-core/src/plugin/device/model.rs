//! 设备探测结果、主人的选择和算出来的交付：串口按清单里的位置各选一个，硬盘是一份全局清单。

use std::collections::BTreeMap;

use bollard::models::DeviceMapping;
use serde::{Deserialize, Serialize};

use super::super::manifest::DeviceClass;

/// 一个可以交给服务的宿主设备。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub class: DeviceClass,
    /// 宿主上的 by-id 路径；dockerd 自己解析它，编号变了也照样能找到设备。
    pub host_path: String,
    /// 宿主上的节点名，如 `ttyUSB0`、`sda`、`nvme0n1`。
    pub node: String,
    /// 交给主人的名称：串口写 by-id 名和现在指向的节点，硬盘写型号和序列号。
    pub name: String,
    /// 装系统的盘。
    pub system: bool,
    /// 节点所属的组，容器要加入才有权限打开它。
    pub gid: u32,
}

/// 主人选了什么。串口按清单里的位置（服务）各选一个，硬盘是一份全局清单。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub serial: BTreeMap<String, Candidate>,
    pub disks: Vec<Candidate>,
}

/// 一次探测的结果。
pub struct Listing {
    pub serial: Vec<Candidate>,
    pub disks: Vec<Candidate>,
    pub usb: bool,
    pub udev: bool,
}

/// 一条交给某个服务的设备。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantedDevice {
    pub class: DeviceClass,
    /// 宿主上的 by-id 路径（NVMe 的控制器是 `/dev/nvmeN`，没有 by-id）。
    pub source: String,
    /// 容器里的路径。
    pub target: String,
    pub gid: u32,
    pub system: bool,
    #[serde(default)]
    pub nvme_admin: bool,
}

/// 一次安装交给服务的全部设备：服务名 → 设备。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceGrant {
    pub services: BTreeMap<String, Vec<GrantedDevice>>,
    /// 恢复时缺设备的服务：保留授权，但不启动它或依赖它的服务。
    pub unavailable: BTreeMap<String, String>,
    /// 宿主有没有 `/run/udev`：有就给拿到设备或 USB 的服务只读挂上，让上游自己的自动发现能用。
    pub udev: bool,
}

impl DeviceGrant {
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
    }

    /// 这个服务拿到的设备。
    pub fn of(&self, service: &str) -> &[GrantedDevice] {
        self.services.get(service).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 主机上所有选中的设备路径和它们现在是否还在：设备状态和拔插监视用。
    pub fn sources(&self) -> Vec<&str> {
        self.services
            .values()
            .flatten()
            .map(|device| device.source.as_str())
            .collect()
    }

    /// 写进容器的 `HostConfig`：设备节点和它们所属的组。
    pub fn apply(&self, service: &str, host: &mut bollard::models::HostConfig) {
        let devices = self.of(service);
        if devices.is_empty() {
            return;
        }
        let mappings = host.devices.get_or_insert_with(Vec::new);
        mappings.extend(devices.iter().map(|device| DeviceMapping {
            path_on_host: Some(device.source.clone()),
            path_in_container: Some(device.target.clone()),
            // 硬盘只读：读 SMART 只需要打开节点，插件拿不到普通的写入口。
            cgroup_permissions: Some(match device.class {
                // 硬盘只读；USB 是整类挂目录、走 cgroup 规则，不在这里。
                DeviceClass::Disk => "r".to_owned(),
                DeviceClass::Serial | DeviceClass::Usb => "rwm".to_owned(),
            }),
        }));
        let mut groups: Vec<String> = devices.iter().map(|d| d.gid.to_string()).collect();
        groups.sort();
        groups.dedup();
        let added = host.group_add.get_or_insert_with(Vec::new);
        for group in groups {
            if !added.contains(&group) {
                added.push(group);
            }
        }
    }
}
