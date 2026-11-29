//! 清单 `devices` 和权限的对应关系、各项写法。

use std::collections::BTreeSet;

use super::super::languages::Languages;
use super::super::manifest::{DeviceClass, DeviceSlot, Manifest, ManifestError, Permission};
use crate::l10n::text;

/// 清单 `devices` 和权限的对应关系、各项写法。服务名是否存在由 [`super::super::package`] 对照 compose 检查。
pub fn validate(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    let invalid = ManifestError::Invalid;
    match &manifest.devices {
        None => {
            for class in DeviceClass::ALL {
                if has_permission(manifest, class) {
                    return Err(invalid(text(
                        langs,
                        "plugin-install-device-needs-slots",
                        &[("permission", class.permission().to_string().into())],
                    )));
                }
            }
            Ok(())
        }
        Some(devices) => {
            if devices.is_empty() {
                return Err(invalid(text(langs, "plugin-install-device-empty", &[])));
            }
            if !devices.disk.is_empty()
                && manifest
                    .optional_permissions
                    .contains_key(&Permission::DevicesDisk)
            {
                return Err(invalid(text(
                    langs,
                    "plugin-install-device-disk-not-optional",
                    &[],
                )));
            }
            for class in DeviceClass::ALL {
                let slots = devices.slots(class);
                if slots.is_empty() {
                    if has_permission(manifest, class) {
                        return Err(invalid(text(
                            langs,
                            "plugin-install-device-needs-slots",
                            &[("permission", class.permission().to_string().into())],
                        )));
                    }
                    continue;
                }
                if !has_permission(manifest, class) {
                    return Err(invalid(text(
                        langs,
                        "plugin-install-device-needs-permission",
                        &[("class", class.as_str().into())],
                    )));
                }
                validate_slots(class, slots, langs)?;
            }
            Ok(())
        }
    }
}

fn has_permission(manifest: &Manifest, class: DeviceClass) -> bool {
    manifest.permissions.contains(&class.permission())
        || (class != DeviceClass::Disk
            && manifest
                .optional_permissions
                .contains_key(&class.permission()))
}

fn validate_slots(
    class: DeviceClass,
    slots: &[DeviceSlot],
    langs: &Languages,
) -> Result<(), ManifestError> {
    let mut services = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for slot in slots {
        if !services.insert(slot.service.as_str()) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-device-service-twice",
                &[
                    ("class", class.as_str().into()),
                    ("service", slot.service.as_str().into()),
                ],
            )));
        }
        match class {
            DeviceClass::Serial => {
                let target = slot.target.as_deref().ok_or_else(|| {
                    ManifestError::Invalid(text(
                        langs,
                        "plugin-install-device-target-required",
                        &[("service", slot.service.as_str().into())],
                    ))
                })?;
                if !target.starts_with('/') {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-install-device-target-absolute",
                        &[
                            ("service", slot.service.as_str().into()),
                            ("target", target.into()),
                        ],
                    )));
                }
                if !targets.insert(target) {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-install-device-target-twice",
                        &[("target", target.into())],
                    )));
                }
            }
            DeviceClass::Usb | DeviceClass::Disk => {
                if let Some(target) = &slot.target {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-install-device-target-unused",
                        &[
                            ("class", class.as_str().into()),
                            ("service", slot.service.as_str().into()),
                            ("target", target.as_str().into()),
                        ],
                    )));
                }
            }
        }
    }
    Ok(())
}
