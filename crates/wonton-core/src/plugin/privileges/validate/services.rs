//! 遍历各服务逐字段校验，再核对清单里声明的权限都用上了。

use std::collections::BTreeMap;

use super::super::super::compose::Service;
use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission};
use super::super::errors::ServiceError;
use super::capabilities::{validate_cap_drop, validate_capabilities};
use super::checks::{UsedPrivileges, check_declared};
use super::devices::validate_devices;
use super::namespaces::validate_namespaces;
use super::network::validate_host_network;
use super::socket::validate_socket;
use crate::l10n::text;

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
