//! 把已校验的 Compose 高权限字段写入 Docker HostConfig。

use bollard::models::{DeviceMapping, HostConfig};

use super::super::compose::{NetworkMode, Service};
use super::super::languages::Languages;
use super::fields::{SecurityOpt, normalize_capability, parse_security_opt};
use crate::l10n::text;

/// 把已校验的 Compose 高权限字段写入 Docker HostConfig。
pub fn apply(service: &Service, host: &mut HostConfig, langs: &Languages) -> Result<(), String> {
    if !service.cap_add.is_empty() {
        host.cap_add = Some(
            service
                .cap_add
                .iter()
                .map(|cap| {
                    normalize_capability(cap).ok_or_else(|| {
                        text(
                            langs,
                            "plugin-install-priv-cap-invalid",
                            &[("cap", cap.into())],
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    if !service.cap_drop.is_empty() {
        host.cap_drop = Some(
            service
                .cap_drop
                .iter()
                .map(|cap| {
                    normalize_capability(cap).ok_or_else(|| {
                        text(
                            langs,
                            "plugin-install-priv-cap-drop-invalid",
                            &[("cap", cap.into())],
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    if service.network_mode == Some(NetworkMode::Host)
        && !service
            .cap_add
            .iter()
            .any(|cap| normalize_capability(cap).as_deref() == Some("NET_RAW"))
    {
        // 宿主网络里的容器带着 Docker 默认的 NET_RAW 能抓别人的包，默认去掉；插件已写 ALL 或 NET_RAW 就不重复。
        let drops = host.cap_drop.get_or_insert_with(Vec::new);
        if !drops.iter().any(|cap| cap == "NET_RAW" || cap == "ALL") {
            drops.push("NET_RAW".to_owned());
        }
    }
    let mut others = Vec::new();
    let mut no_new_privileges = None;
    for opt in &service.security_opt {
        match parse_security_opt(opt, langs)? {
            SecurityOpt::NoNewPrivileges(value) => no_new_privileges = Some(value),
            SecurityOpt::Other => others.push(opt.clone()),
        }
    }
    if !others.is_empty() {
        host.security_opt = Some(others);
    }
    // 插件容器默认 no-new-privileges:true；写了 no-new-privileges:false 才退回 Docker 默认。
    if no_new_privileges != Some(false) {
        host.security_opt
            .get_or_insert_with(Vec::new)
            .push("no-new-privileges:true".to_owned());
    }
    if service.pid.as_deref() == Some("host") {
        host.pid_mode = Some("host".to_owned());
    }
    if service.ipc.as_deref() == Some("host") {
        host.ipc_mode = Some("host".to_owned());
    }
    if service.privileged == Some(true) {
        host.privileged = Some(true);
    }
    for device in &service.devices {
        let (source, target, permissions) = device.paths(langs)?;
        host.devices
            .get_or_insert_with(Vec::new)
            .push(DeviceMapping {
                path_on_host: Some(source),
                path_in_container: Some(target),
                cgroup_permissions: Some(permissions),
            });
    }
    Ok(())
}
