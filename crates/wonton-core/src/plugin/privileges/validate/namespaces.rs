//! `pid`、`ipc`、`security_opt`、`privileged` 这些命名空间与加固字段的校验。

use super::super::super::compose::Service;
use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission};
use super::super::errors::ServiceError;
use super::super::fields::{SecurityOpt, parse_security_opt};
use super::checks::{UsedPrivileges, require};
use crate::l10n::text;

pub(super) fn validate_namespaces(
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
