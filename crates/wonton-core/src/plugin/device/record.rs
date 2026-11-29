//! 安装记录里的设备：写入、还原名字，和确认设备还在不在。

use std::path::Path;

use super::model::{DeviceGrant, Selection};

/// 记录里存下来的设备：升级时按它还原，卸载时随记录删掉。
pub fn record(
    grant: &DeviceGrant,
    selection: &Selection,
) -> Vec<super::super::store::InstalledDevice> {
    let name = |source: &str| -> String {
        selection
            .serial
            .values()
            .chain(selection.disks.iter())
            .find(|candidate| candidate.host_path == source)
            .map_or_else(|| source.to_owned(), |candidate| candidate.name.clone())
    };
    grant
        .services
        .iter()
        .flat_map(|(service, devices)| {
            devices
                .iter()
                .map(|device| super::super::store::InstalledDevice {
                    service: service.clone(),
                    class: device.class,
                    source: device.source.clone(),
                    target: device.target.clone(),
                    name: name(&device.source),
                    gid: device.gid,
                    system: device.system,
                    nvme_admin: device.nvme_admin,
                })
        })
        .collect()
}

pub(super) fn record_name(device: &super::super::store::InstalledDevice) -> String {
    if device.name.is_empty() {
        device
            .source
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned()
    } else {
        device.name.clone()
    }
}

/// 记录里现在不在的设备名。`dev` 是核心看到的宿主 `/dev`，核心在容器里时不是 `/dev`。
pub fn missing(record: &super::super::store::InstalledRecord, dev: Option<&Path>) -> Vec<String> {
    record
        .devices
        .iter()
        .filter(|device| !present(dev, &device.source))
        .map(record_name)
        .collect()
}

/// 一条设备记录在宿主上还在不在。
pub fn present(dev: Option<&Path>, source: &str) -> bool {
    let path = match dev {
        Some(dev) => dev.join(source.trim_start_matches("/dev/")),
        None => Path::new(source).to_owned(),
    };
    path.exists()
}
