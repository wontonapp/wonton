//! `network_mode: host` 的权限对应和下不了的字段组合。

use super::super::super::compose::{NetworkMode, Service};
use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission, Sso};
use super::super::errors::ServiceError;
use super::checks::{UsedPrivileges, require};
use crate::l10n::text;

pub(super) fn validate_host_network(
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
