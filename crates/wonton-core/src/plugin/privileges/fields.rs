//! 清单权限和 Compose 权限字段的写法：规范化、分类和风险级别。

use super::super::languages::Languages;
use super::super::manifest::Permission;
use crate::l10n::text;

pub const DOCKER_SOCKET: &str = "/var/run/docker.sock";

/// `cap_add` 的风险级别。名单外能力按最高级处理。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityRisk {
    High,
    VeryHigh,
    Highest,
}

/// 规范化并校验 Compose 的 capability 名字。
pub fn normalize_capability(name: &str) -> Option<String> {
    let name = name.trim().to_ascii_uppercase();
    (!name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
    .then_some(name)
}

pub fn capability_permission(name: &str) -> Permission {
    Permission::Capability {
        name: normalize_capability(name).unwrap_or_else(|| name.trim().to_ascii_uppercase()),
    }
}

/// `cap_add` 的风险级别；未列出的 Linux capability 一律按最高级。
pub fn capability_risk(name: &str) -> CapabilityRisk {
    match normalize_capability(name).as_deref() {
        Some(
            "NET_ADMIN" | "NET_RAW" | "NET_BIND_SERVICE" | "SYS_TIME" | "SYS_NICE" | "IPC_LOCK",
        ) => CapabilityRisk::VeryHigh,
        _ => CapabilityRisk::Highest,
    }
}

/// `security_opt` 的一条写法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityOpt {
    /// `no-new-privileges`：`true` 等于核心默认的加固，`false` 退回 Docker 默认。
    NoNewPrivileges(bool),
    /// 其他写法，要 `security.opt` 权限并原样交给 Docker。
    Other,
}

/// 按 Docker 的解析规则分类：名字大小写敏感，`:` 和 `=` 都是分隔符，值按 ParseBool 收。
pub fn parse_security_opt(opt: &str, langs: &Languages) -> Result<SecurityOpt, String> {
    let (name, value) = match opt.split_once([':', '=']) {
        Some((name, value)) => (name, Some(value)),
        None => (opt, None),
    };
    if name != "no-new-privileges" {
        return Ok(SecurityOpt::Other);
    }
    match value.map(str::to_ascii_lowercase).as_deref() {
        None | Some("true" | "t" | "1") => Ok(SecurityOpt::NoNewPrivileges(true)),
        Some("false" | "f" | "0") => Ok(SecurityOpt::NoNewPrivileges(false)),
        Some(_) => Err(text(
            langs,
            "plugin-install-priv-security-opt-invalid",
            &[("opt", opt.into())],
        )),
    }
}

/// 权限对应的风险级别，供确认页和清单限制共用。
pub fn risk(permission: &Permission) -> Option<CapabilityRisk> {
    match permission {
        Permission::EgressProxy
        | Permission::NetworkLan
        | Permission::DevicesGpu
        | Permission::DevicesSerial
        | Permission::DevicesUsb
        | Permission::Device { .. } => Some(CapabilityRisk::High),
        // 硬盘能读到整盘上的数据，还带着能发写命令的 SYS_RAWIO。
        Permission::DevicesDisk => Some(CapabilityRisk::VeryHigh),
        Permission::Capability { name } => Some(capability_risk(name)),
        Permission::NetworkHost => Some(CapabilityRisk::VeryHigh),
        Permission::HostPid
        | Permission::HostIpc
        | Permission::SecurityOpt
        | Permission::Privileged
        | Permission::DockerSocket => Some(CapabilityRisk::Highest),
        _ => None,
    }
}

/// 可以声明成可选、默认关的权限（ADR-0057）。判据：关着时整段字段能拿掉，插件还能运行。
pub fn may_be_optional(permission: &Permission) -> bool {
    matches!(
        permission,
        Permission::DockerSocket
            | Permission::DevicesGpu
            | Permission::DevicesSerial
            | Permission::DevicesUsb
            // 由 [`super::super::device::validate`] 拦下，说清为什么不能可选。
            | Permission::DevicesDisk
    )
}

/// 开着时注入给插件的变量名（ADR-0057）。注入给这个插件的所有服务，关着时不定义。
pub fn permission_var(permission: &Permission) -> Option<&'static str> {
    match permission {
        Permission::DockerSocket => Some("WONTON_PERMISSION_DOCKER_SOCKET"),
        Permission::DevicesGpu => Some("WONTON_PERMISSION_DEVICES_GPU"),
        Permission::DevicesSerial => Some("WONTON_PERMISSION_DEVICES_SERIAL"),
        Permission::DevicesUsb => Some("WONTON_PERMISSION_DEVICES_USB"),
        _ => None,
    }
}

/// 固定设备不扩大宿主路径的允许范围；串口和 USB 由后续的设备选择流程处理。
pub fn is_fixed_device(path: &str) -> bool {
    matches!(path, "/dev/net/tun" | "/dev/fuse")
}
