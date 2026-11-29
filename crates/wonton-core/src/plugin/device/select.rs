//! 把请求里的 ID 对应到设备上，以及安装记录里选过的设备还原成选择。

use std::collections::BTreeSet;

use super::super::manifest::{DeviceClass, ManifestDevices, Permission};
use super::model::{Candidate, Listing, Selection};
use super::problem::SelectionProblem;

/// 把请求里的 ID 对应到设备上：认不出、重复、必需位置缺了都是错误。
pub fn resolve(
    devices: &ManifestDevices,
    ids: &[String],
    listing: &Listing,
    granted: &[Permission],
) -> Result<Selection, SelectionProblem> {
    let mut selection = Selection::default();
    let mut disk_seen = BTreeSet::new();
    for id in ids {
        if let Some(rest) = id.strip_prefix("serial:") {
            let (slot, path) = rest
                .split_once(':')
                .ok_or_else(|| SelectionProblem::Unknown(id.clone()))?;
            let index: usize = slot
                .parse()
                .map_err(|_| SelectionProblem::Unknown(id.clone()))?;
            let slot = devices
                .serial
                .get(index)
                .ok_or_else(|| SelectionProblem::Unknown(id.clone()))?;
            let candidate = listing
                .serial
                .iter()
                .find(|candidate| candidate.host_path == path)
                .ok_or_else(|| SelectionProblem::Unavailable(id.clone()))?;
            if selection
                .serial
                .insert(slot.service.clone(), candidate.clone())
                .is_some()
            {
                return Err(SelectionProblem::Twice(id.clone()));
            }
        } else if let Some(rest) = id.strip_prefix("disk:") {
            let (path, nvme) = rest
                .strip_prefix("nvme:")
                .map_or((rest, false), |path| (path, true));
            if devices.disk.is_empty() {
                return Err(SelectionProblem::NotADisk);
            }
            let candidate = listing
                .disks
                .iter()
                .find(|candidate| {
                    candidate.host_path == path && candidate.node.starts_with("nvme") == nvme
                })
                .ok_or_else(|| SelectionProblem::Unavailable(id.clone()))?;
            if !disk_seen.insert(path) {
                return Err(SelectionProblem::Twice(id.clone()));
            }
            selection.disks.push(candidate.clone());
        } else {
            return Err(SelectionProblem::Unknown(id.clone()));
        }
    }
    if granted.contains(&Permission::DevicesSerial)
        && let Some(slot) = devices
            .serial
            .iter()
            .find(|slot| !slot.optional && !selection.serial.contains_key(&slot.service))
    {
        return Err(SelectionProblem::Missing(slot.service.clone()));
    }
    Ok(selection)
}

/// 安装记录里选的设备还原成选择：升级时沿用，主人重新选过就整个换成新的。
pub fn selection_from_record(
    devices: &ManifestDevices,
    record: &[super::super::store::InstalledDevice],
) -> Selection {
    let mut selection = Selection::default();
    for slot in &devices.serial {
        if let Some(device) = record
            .iter()
            .find(|device| device.service == slot.service && device.class == DeviceClass::Serial)
        {
            selection
                .serial
                .insert(slot.service.clone(), candidate_from_record(device));
        }
    }
    let mut seen = BTreeSet::new();
    for device in record.iter().filter(|device| {
        !devices.disk.is_empty()
            && device.class == DeviceClass::Disk
            && device.source.starts_with("/dev/disk/by-id/")
    }) {
        if seen.insert(device.source.as_str()) {
            selection.disks.push(candidate_from_record(device));
        }
    }
    selection
}

fn candidate_from_record(device: &super::super::store::InstalledDevice) -> Candidate {
    Candidate {
        class: device.class,
        host_path: device.source.clone(),
        node: device
            .target
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned(),
        name: if device.name.is_empty() {
            device.target.clone()
        } else {
            device.name.clone()
        },
        system: device.system,
        gid: device.gid,
    }
}
