//! `cap_add`、`cap_drop` 的写法校验和权限对应。

use super::super::super::compose::Service;
use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission};
use super::super::errors::ServiceError;
use super::super::fields::normalize_capability;
use super::checks::{UsedPrivileges, require};
use crate::l10n::text;

pub(super) fn validate_capabilities(
    manifest: &Manifest,
    name: &str,
    service: &Service,
    used: &mut UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    for cap in &service.cap_add {
        let capability = normalize_capability(cap).ok_or_else(|| {
            ServiceError::new(
                name,
                text(
                    langs,
                    "plugin-install-priv-cap-invalid",
                    &[("cap", cap.into())],
                ),
            )
        })?;
        // 读 SMART 的 SYS_RAWIO 随 `devices.disk` 由核心给，插件不用也不能为此另写 `cap.SYS_RAWIO`（ADR-0036）。
        let from_disk = capability == "SYS_RAWIO"
            && manifest
                .devices
                .as_ref()
                .is_some_and(|devices| devices.disk.iter().any(|slot| slot.service == name));
        if from_disk {
            used.caps.insert(capability);
            continue;
        }
        require(
            manifest,
            Permission::Capability {
                name: capability.clone(),
            },
            name,
            &format!("cap_add: {cap}"),
            langs,
        )?;
        used.caps.insert(capability);
    }
    Ok(())
}

/// `cap_drop` 只减不加，不对应任何权限；值和 `cap_add` 一样规范化，`ALL` 也收。
pub(super) fn validate_cap_drop(
    name: &str,
    service: &Service,
    langs: &Languages,
) -> Result<(), ServiceError> {
    for cap in &service.cap_drop {
        if normalize_capability(cap).is_none() {
            return Err(ServiceError::new(
                name,
                text(
                    langs,
                    "plugin-install-priv-cap-drop-invalid",
                    &[("cap", cap.into())],
                ),
            ));
        }
    }
    Ok(())
}
