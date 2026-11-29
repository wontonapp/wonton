use crate::l10n;
use crate::plugin::languages::Languages;

use super::super::is_private;
use super::super::probe::{HostAddress, HostInterface, HostNetwork};
use super::{Candidate, DockerBridges, Host, Kind};

/// 把检测结果整理成候选网卡和默认路由。
pub fn classify(network: &HostNetwork, docker: &DockerBridges, langs: &Languages) -> Host {
    let kinds: Vec<(&HostInterface, Option<Kind>)> = network
        .interfaces
        .iter()
        .map(|interface| (interface, kind(interface, docker)))
        .collect();
    let default = network
        .routes
        .iter()
        .min_by_key(|route| route.metric)
        .map(|route| route.interface.clone());
    let mut candidates: Vec<Candidate> = kinds
        .iter()
        .filter_map(|(interface, kind)| {
            let kind = (*kind)?;
            let mut addresses: Vec<HostAddress> = interface
                .addresses
                .iter()
                .filter(|a| is_private(a.ip))
                .cloned()
                .collect();
            addresses.sort_by_key(|a| a.ip.is_ipv6());
            (!addresses.is_empty()).then(|| Candidate {
                name: interface.name.clone(),
                kind,
                addresses,
                default_route: default.as_deref() == Some(interface.name.as_str()),
            })
        })
        .collect();
    candidates.sort_by(|a, b| (!a.default_route, &a.name).cmp(&(!b.default_route, &b.name)));
    let default_route = default.map(|name| {
        let why = match kinds.iter().find(|(i, _)| i.name == name) {
            Some((_, None)) => Some(l10n::text(langs, "plugin-settings-lan-bridge-or-veth", &[])),
            Some((_, Some(kind))) if kind.is_virtual() => Some(kind.describe(langs)),
            _ => None,
        };
        (name, why)
    });
    Host {
        candidates,
        default_route,
        desktop_vm: super::super::platform::desktop_vm(network),
    }
}

/// 网卡的类型；Docker 的网桥、veth 和环回网卡为 `None`，连候选都不进。
fn kind(interface: &HostInterface, docker: &DockerBridges) -> Option<Kind> {
    let docker_bridge = docker.names.contains(&interface.name)
        || interface
            .addresses
            .iter()
            .any(|a| docker.gateways.contains(&a.ip));
    let veth =
        interface.linked && interface.devtype.is_none() && !interface.physical && !interface.tun;
    if interface.loopback || docker_bridge || veth {
        return None;
    }
    Some(match interface.devtype.as_deref() {
        Some("bridge") => Kind::Bridge,
        Some("wlan") => Kind::Wifi,
        Some("wireguard") => Kind::WireGuard,
        _ if interface.tun => Kind::Tunnel,
        None if interface.physical => Kind::Ethernet,
        _ => Kind::Other,
    })
}
