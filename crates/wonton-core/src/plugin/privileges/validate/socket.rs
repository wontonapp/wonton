//! docker.sock 挂载的校验。

use super::super::super::compose::{Service, VolumeEntry, VolumeType};
use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission};
use super::super::errors::ServiceError;
use super::super::fields::DOCKER_SOCKET;
use super::checks::{UsedPrivileges, require};
use crate::l10n::text;

pub(super) fn validate_socket(
    manifest: &Manifest,
    name: &str,
    service: &Service,
    used: &mut UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    for entry in &service.volumes {
        let Some((source, target, read_only)) = volume_mount(entry) else {
            continue;
        };
        if source == DOCKER_SOCKET || target == DOCKER_SOCKET {
            if source != DOCKER_SOCKET || target != DOCKER_SOCKET || read_only {
                return Err(ServiceError::new(
                    name,
                    text(langs, "plugin-install-priv-socket-mount", &[]),
                ));
            }
            require(
                manifest,
                Permission::DockerSocket,
                name,
                "docker.sock 挂载",
                langs,
            )?;
            used.socket = true;
        }
    }
    Ok(())
}

fn volume_mount(entry: &VolumeEntry) -> Option<(String, String, bool)> {
    match entry {
        VolumeEntry::Short(text) => {
            let parts: Vec<&str> = text.split(':').collect();
            let (source, target, mode) = match parts.as_slice() {
                [source, target] => (*source, *target, ""),
                [source, target, mode] => (*source, *target, *mode),
                _ => return None,
            };
            Some((
                source.to_owned(),
                target.to_owned(),
                mode.split(',').any(|item| item == "ro"),
            ))
        }
        VolumeEntry::Long(volume) if volume.kind == VolumeType::Bind => Some((
            volume.source.clone()?,
            volume.target.clone(),
            volume.read_only,
        )),
        _ => None,
    }
}
