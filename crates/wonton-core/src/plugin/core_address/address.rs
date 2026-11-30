use std::net::Ipv4Addr;

use bollard::models::{Ipam, IpamConfig, NetworkInspect};
use ipnet::Ipv4Net;

use super::super::docker::EngineError;
use super::super::languages::Languages;
use crate::l10n;

/// 第一次渲染时网络还没建，用这个占位（文档用的地址，RFC 5737），建好网络后再渲染一次。`plugin check` 也用它判断
/// 插件有没有引用 `WONTON_CORE_ADDRESS`。
pub const PLACEHOLDER: &str = "192.0.2.254";

/// 注入给 `webui.sso: proxy` 的插件的插值变量。
pub const VAR: &str = "WONTON_CORE_ADDRESS";

/// 同一个地址的 CIDR 写法（`<地址>/32`），直接写进应用的“信任的代理地址”：有的应用只收 CIDR。
pub const CIDR_VAR: &str = "WONTON_GATEWAY_CIDR";

/// 留给核心的地址：网段的最后一个可用地址。
pub fn last_usable(subnet: Ipv4Net) -> Option<Ipv4Addr> {
    // 网段小到前一半和后一半放不下容器和核心时，Docker 也不会自动分配。
    (subnet.prefix_len() <= 30).then(|| Ipv4Addr::from(subnet.broadcast().to_bits() - 1))
}

/// 出口容器在插件网络里的固定地址：核心地址的前一个（倒数第二个可用地址）。网段小到只剩网关和核心时为空。
pub(in crate::plugin) fn egress_address(
    subnet: Ipv4Net,
    gateway: Option<&str>,
) -> Option<Ipv4Addr> {
    let address = Ipv4Addr::from(last_usable(subnet)?.to_bits() - 1);
    (address > subnet.network() && gateway != Some(address.to_string().as_str())).then_some(address)
}

/// 容器自动分配用的范围：网段的前一半。
pub(super) fn lower_half(subnet: Ipv4Net) -> Option<Ipv4Net> {
    subnet.subnets(subnet.prefix_len() + 1).ok()?.next()
}

/// 插件网络的地址配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    pub subnet: Ipv4Net,
    /// `isolated` 的网络 Docker 不分配网关。
    pub gateway: Option<String>,
    /// 配了 `IPRange`：已经给核心留出了地址。
    pub reserved: bool,
}

/// 第一个 IPv4 网段的配置。
pub(crate) fn layout_of(network: &NetworkInspect) -> Option<Layout> {
    let configs = network.ipam.as_ref()?.config.as_ref()?;
    configs.iter().find_map(|config| {
        Some(Layout {
            subnet: config.subnet.as_deref()?.parse().ok()?,
            gateway: config.gateway.clone().filter(|g| !g.is_empty()),
            reserved: config.ip_range.as_deref().is_some_and(|r| !r.is_empty()),
        })
    })
}

/// 用 `subnet` 建网络时的 IPAM：`IPRange` 只给前一半。
pub(super) fn reserved_ipam(subnet: Ipv4Net, gateway: Option<String>) -> Option<Ipam> {
    last_usable(subnet)?;
    Some(Ipam {
        config: Some(vec![IpamConfig {
            subnet: Some(subnet.to_string()),
            ip_range: Some(lower_half(subnet)?.to_string()),
            gateway,
            ..Default::default()
        }]),
        ..Default::default()
    })
}

pub(super) fn no_layout(langs: &Languages, context: &str) -> EngineError {
    EngineError::Rejected {
        context: context.to_owned(),
        message: l10n::text(langs, "plugin-install-coreaddr-no-ipv4-layout", &[]),
    }
}
