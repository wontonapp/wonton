//! 安装和升级时的设备解析与交付。

use super::super::languages::Languages;
use super::super::manifest::{DeviceClass, Manifest, ManifestDevices, Permission};
use super::grant::grant;
use super::host::HostDevices;
use super::model::{DeviceGrant, Listing};
use super::problem::SelectionProblem;
use super::problem::{invalid_selection, selection_error};
use super::record::record;
use super::select::{resolve, selection_from_record};
use crate::l10n::text;

impl super::super::manager::PluginManager {
    /// 这台主机上能选的设备。核心看不到宿主 `/dev` 时是原因。
    pub(in crate::plugin) fn device_listing(&self) -> Result<Listing, String> {
        let langs = self.owner_languages();
        HostDevices::new(&self.host, self.cfg.data_dir.clone()).list(&langs)
    }
}

impl super::super::manager::PluginManager {
    /// 安装请求里的设备选择。没申请设备时请求里也得是空的。
    pub(in crate::plugin) fn resolve_devices(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        chosen: &[String],
        nvme_confirmed: bool,
        langs: &Languages,
    ) -> Result<
        (DeviceGrant, Vec<super::super::store::InstalledDevice>),
        super::super::manager::InstallError,
    > {
        let Some(devices) = &manifest.devices else {
            if !chosen.is_empty() {
                return Err(invalid_selection(SelectionProblem::NotADisk.message(langs)));
            }
            return Ok((DeviceGrant::default(), Vec::new()));
        };
        if !DeviceClass::ALL
            .iter()
            .any(|class| granted.contains(&class.permission()))
            && chosen.is_empty()
        {
            return Ok((DeviceGrant::default(), Vec::new()));
        }
        let listing = self
            .device_listing()
            .map_err(super::super::manager::InstallError::DeviceUnavailable)?;
        check_usb(devices, granted, &listing, langs)?;
        let selection = resolve(devices, chosen, &listing, granted)
            .map_err(|problem| selection_error(problem, langs))?;
        let grant = grant(devices, &selection, granted, listing.udev, nvme_confirmed);
        let record = record(&grant, &selection);
        Ok((grant, record))
    }

    /// 请求没带新选择时沿用记录，并用本次探测的节点和 GID 刷新；选过的设备缺失不能静默丢掉。
    pub(in crate::plugin) fn upgrade_devices(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        installed: &[super::super::store::InstalledDevice],
        chosen: &[String],
        langs: &Languages,
    ) -> Result<
        (DeviceGrant, Vec<super::super::store::InstalledDevice>),
        super::super::manager::InstallError,
    > {
        let Some(devices) = &manifest.devices else {
            if !chosen.is_empty() {
                return Err(invalid_selection(SelectionProblem::NotADisk.message(langs)));
            }
            return Ok((DeviceGrant::default(), Vec::new()));
        };
        if !DeviceClass::ALL
            .iter()
            .any(|class| granted.contains(&class.permission()))
            && chosen.is_empty()
        {
            return Ok((DeviceGrant::default(), Vec::new()));
        }
        let listing = self
            .device_listing()
            .map_err(super::super::manager::InstallError::DeviceUnavailable)?;
        check_usb(devices, granted, &listing, langs)?;
        let mut selection = if chosen.is_empty() {
            selection_from_record(devices, installed)
        } else {
            resolve(devices, chosen, &listing, granted)
                .map_err(|problem| selection_error(problem, langs))?
        };
        if !granted.contains(&Permission::DevicesSerial) {
            selection.serial.clear();
        }
        if !granted.contains(&Permission::DevicesDisk) {
            selection.disks.clear();
        }
        for candidate in selection
            .serial
            .values_mut()
            .chain(selection.disks.iter_mut())
        {
            let current = listing
                .serial
                .iter()
                .chain(&listing.disks)
                .find(|current| {
                    current.class == candidate.class && current.host_path == candidate.host_path
                })
                .ok_or_else(|| {
                    super::super::manager::InstallError::DeviceUnavailable(text(
                        langs,
                        "plugin-install-device-gone",
                        &[("devices", candidate.name.as_str().into())],
                    ))
                })?;
            if candidate.class == DeviceClass::Disk
                && candidate.node.starts_with("nvme") != current.node.starts_with("nvme")
            {
                return Err(super::super::manager::InstallError::DeviceUnavailable(
                    text(
                        langs,
                        "plugin-install-device-gone",
                        &[("devices", candidate.name.as_str().into())],
                    ),
                ));
            }
            *candidate = current.clone();
        }
        if granted.contains(&Permission::DevicesSerial)
            && let Some(slot) = devices
                .serial
                .iter()
                .find(|slot| !slot.optional && !selection.serial.contains_key(&slot.service))
        {
            return Err(selection_error(
                SelectionProblem::Missing(slot.service.clone()),
                langs,
            ));
        }
        let grant = grant(devices, &selection, granted, listing.udev, true);
        let record = record(&grant, &selection);
        Ok((grant, record))
    }
}

fn check_usb(
    devices: &ManifestDevices,
    granted: &[Permission],
    listing: &Listing,
    langs: &Languages,
) -> Result<(), super::super::manager::InstallError> {
    if !devices.usb.is_empty() && granted.contains(&Permission::DevicesUsb) && !listing.usb {
        return Err(selection_error(
            SelectionProblem::Unavailable("/dev/bus/usb".to_owned()),
            langs,
        ));
    }
    Ok(())
}
