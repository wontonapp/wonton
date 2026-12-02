//! `devices` 字段的写法校验和权限对应。

use super::super::super::compose::Service;
use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission};
use super::super::errors::ServiceError;
use super::super::fields::is_fixed_device;
use super::checks::{UsedPrivileges, require};
use crate::l10n::text;

pub(super) fn validate_devices(
    manifest: &Manifest,
    name: &str,
    service: &Service,
    used: &mut UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    for device in &service.devices {
        let (source, target, permissions) = device
            .paths(langs)
            .map_err(|message| ServiceError::new(name, message))?;
        if !is_fixed_device(&source) {
            return Err(ServiceError::new(
                name,
                text(
                    langs,
                    "plugin-install-priv-device-not-allowed",
                    &[("source", source.into())],
                ),
            ));
        }
        if !target.starts_with('/') {
            return Err(ServiceError::new(
                name,
                text(
                    langs,
                    "plugin-install-priv-device-absolute",
                    &[("target", target.into())],
                ),
            ));
        }
        if permissions.is_empty()
            || permissions
                .bytes()
                .any(|byte| !matches!(byte, b'r' | b'w' | b'm'))
        {
            return Err(ServiceError::new(
                name,
                text(
                    langs,
                    "plugin-install-priv-device-mode",
                    &[
                        ("source", source.into()),
                        ("permissions", permissions.into()),
                    ],
                ),
            ));
        }
        require(
            manifest,
            Permission::Device {
                path: source.clone(),
            },
            name,
            &format!("devices: {source}"),
            langs,
        )?;
        used.devices.insert(source);
    }
    Ok(())
}
