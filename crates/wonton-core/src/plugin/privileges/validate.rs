//! Compose 高权限字段与清单权限的逐项校验。

use std::collections::{BTreeMap, BTreeSet};

use super::super::compose::{NetworkMode, Service, VolumeEntry, VolumeType};
use super::super::languages::Languages;
use super::super::manifest::{Manifest, ManifestError, ManifestExt, Permission, PluginKind, Sso};
use super::errors::ServiceError;
use super::fields::{
    CapabilityRisk, DOCKER_SOCKET, SecurityOpt, is_fixed_device, may_be_optional,
    normalize_capability, parse_security_opt, risk,
};
use crate::l10n::text;

/// `optional_permissions` 的键和 `off_loss`：在允许名单里、不和必需的重复、每种语言都写了。
pub fn validate_optional(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    for (permission, optional) in &manifest.optional_permissions {
        if !may_be_optional(permission) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-optional-not-allowed",
                &[("permission", permission.to_string().into())],
            )));
        }
        if manifest.permissions.contains(permission) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-optional-declared-twice",
                &[("permission", permission.to_string().into())],
            )));
        }
        let complete = ["zh", "en"].iter().all(|lang| {
            optional
                .off_loss
                .get(*lang)
                .is_some_and(|text| !text.trim().is_empty())
        });
        if !complete {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-optional-off-loss",
                &[("permission", permission.to_string().into())],
            )));
        }
    }
    Ok(())
}

/// 清单级别的权限约束。
pub fn validate_manifest(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    let restricted = manifest.kind == PluginKind::Agent
        || manifest.permissions.contains(&Permission::MatrixBot)
        || manifest.bots.is_some();
    if restricted
        && let Some(permission) = manifest.all_permissions().find(|permission| {
            matches!(
                risk(permission),
                Some(CapabilityRisk::VeryHigh | CapabilityRisk::Highest)
            )
        })
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-install-priv-agent-high-risk",
            &[("permission", permission.to_string().into())],
        )));
    }
    if let Some(permission) = manifest
        .all_permissions()
        .find_map(|permission| match permission {
            Permission::Device { path } if !is_fixed_device(path) => Some(path),
            _ => None,
        })
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-install-priv-fixed-device",
            &[("permission", permission.into())],
        )));
    }
    Ok(())
}

#[derive(Default)]
struct UsedPrivileges {
    caps: BTreeSet<String>,
    devices: BTreeSet<String>,
    host: bool,
    pid: bool,
    ipc: bool,
    security: bool,
    privileged: bool,
    socket: bool,
}

/// Compose 字段与清单权限必须逐项对应；这是安装、预览和 `plugin check` 共用的校验。
pub fn validate_services(
    manifest: &Manifest,
    services: &BTreeMap<String, Service>,
    langs: &Languages,
) -> Result<(), ServiceError> {
    let mut used = UsedPrivileges::default();
    for (name, service) in services {
        validate_service(manifest, name, service, &mut used, langs)?;
    }
    validate_used_permissions(manifest, &used, langs)
}

fn validate_service(
    manifest: &Manifest,
    name: &str,
    service: &Service,
    used: &mut UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    validate_host_network(manifest, name, service, used, langs)?;
    validate_capabilities(manifest, name, service, used, langs)?;
    validate_cap_drop(name, service, langs)?;
    validate_devices(manifest, name, service, used, langs)?;
    validate_namespaces(manifest, name, service, used, langs)?;
    validate_socket(manifest, name, service, used, langs)
}

fn validate_host_network(
    manifest: &Manifest,
    name: &str,
    service: &Service,
    used: &mut UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    if service.network_mode != Some(NetworkMode::Host) {
        return Ok(());
    }
    used.host = true;
    require(
        manifest,
        Permission::NetworkHost,
        name,
        "network_mode: host",
        langs,
    )?;
    if manifest.permissions.contains(&Permission::Notify) {
        // 发信按来源网段认插件（ADR-0047）；宿主网络的信从网桥地址来，认不出来源会被丢，
        // 所以装时就拒（ADR-0056），失败即停。
        return Err(ServiceError::new(
            name,
            text(langs, "plugin-install-priv-host-network-mail", &[]),
        ));
    }
    if manifest
        .lan
        .as_ref()
        .is_some_and(|lan| lan.ports.iter().any(|port| port.service == name))
    {
        return Err(ServiceError::new(
            name,
            text(langs, "plugin-install-priv-host-network-ports", &[]),
        ));
    }
    if manifest
        .webui
        .as_ref()
        .is_some_and(|webui| webui.service == name)
    {
        let webui = manifest
            .webui
            .as_ref()
            .expect("上面的条件已确认 webui 存在");
        if webui.sso == Sso::Proxy {
            return Err(ServiceError::new(
                name,
                text(langs, "plugin-install-priv-host-network-sso", &[]),
            ));
        }
    }
    Ok(())
}

fn validate_capabilities(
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
fn validate_cap_drop(name: &str, service: &Service, langs: &Languages) -> Result<(), ServiceError> {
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

fn validate_devices(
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

fn validate_namespaces(
    manifest: &Manifest,
    name: &str,
    service: &Service,
    used: &mut UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    if let Some(pid) = &service.pid {
        if pid != "host" {
            return Err(ServiceError::new(
                name,
                text(langs, "plugin-install-priv-pid-host-only", &[]),
            ));
        }
        require(manifest, Permission::HostPid, name, "pid: host", langs)?;
        used.pid = true;
    }
    if let Some(ipc) = &service.ipc {
        if ipc != "host" {
            return Err(ServiceError::new(
                name,
                text(langs, "plugin-install-priv-ipc-host-only", &[]),
            ));
        }
        require(manifest, Permission::HostIpc, name, "ipc: host", langs)?;
        used.ipc = true;
    }
    // no-new-privileges 的写法等于默认加固或退回 Docker 默认，都不是权限；其余写法照 ADR-0036 要 security.opt。
    let mut gated = false;
    for opt in &service.security_opt {
        match parse_security_opt(opt, langs).map_err(|message| ServiceError::new(name, message))? {
            SecurityOpt::NoNewPrivileges(_) => {}
            SecurityOpt::Other => gated = true,
        }
    }
    if gated {
        require(
            manifest,
            Permission::SecurityOpt,
            name,
            "security_opt",
            langs,
        )?;
        used.security = true;
    }
    if service.privileged == Some(true) {
        require(
            manifest,
            Permission::Privileged,
            name,
            "privileged: true",
            langs,
        )?;
        used.privileged = true;
    }
    Ok(())
}

fn validate_socket(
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

fn validate_used_permissions(
    manifest: &Manifest,
    used: &UsedPrivileges,
    langs: &Languages,
) -> Result<(), ServiceError> {
    check_declared(
        manifest,
        Permission::NetworkHost,
        used.host,
        "network_mode: host",
        langs,
    )?;
    check_declared(manifest, Permission::HostPid, used.pid, "pid: host", langs)?;
    check_declared(manifest, Permission::HostIpc, used.ipc, "ipc: host", langs)?;
    check_declared(
        manifest,
        Permission::SecurityOpt,
        used.security,
        "security_opt",
        langs,
    )?;
    check_declared(
        manifest,
        Permission::Privileged,
        used.privileged,
        "privileged: true",
        langs,
    )?;
    check_declared(
        manifest,
        Permission::DockerSocket,
        used.socket,
        "docker.sock 挂载",
        langs,
    )?;
    for permission in &manifest.permissions {
        match permission {
            Permission::Capability { name } if !used.caps.contains(name) => {
                return Err(ServiceError::new(
                    "*",
                    text(
                        langs,
                        "plugin-install-priv-missing-cap-add",
                        &[("permission", permission.to_string().into())],
                    ),
                ));
            }
            Permission::Device { path } if !used.devices.contains(path) => {
                return Err(ServiceError::new(
                    "*",
                    text(
                        langs,
                        "plugin-install-priv-missing-devices",
                        &[("permission", permission.to_string().into())],
                    ),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn require(
    manifest: &Manifest,
    permission: Permission,
    service: &str,
    field: &str,
    langs: &Languages,
) -> Result<(), ServiceError> {
    if manifest.permissions.contains(&permission)
        || manifest.optional_permissions.contains_key(&permission)
    {
        Ok(())
    } else {
        Err(ServiceError::new(
            service,
            text(
                langs,
                "plugin-install-priv-field-requires",
                &[
                    ("field", field.into()),
                    ("permission", permission.to_string().into()),
                ],
            ),
        ))
    }
}

fn check_declared(
    manifest: &Manifest,
    permission: Permission,
    used: bool,
    field: &str,
    langs: &Languages,
) -> Result<(), ServiceError> {
    if (manifest.permissions.contains(&permission)
        || manifest.optional_permissions.contains_key(&permission))
        && !used
    {
        Err(ServiceError::new(
            "*",
            text(
                langs,
                "plugin-install-priv-missing-field",
                &[
                    ("permission", permission.to_string().into()),
                    ("field", field.into()),
                ],
            ),
        ))
    } else {
        Ok(())
    }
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
