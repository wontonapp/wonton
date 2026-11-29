use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use wonton_protocol::{LanChoice, LanFailure};

use super::super::announce::Announced;
use crate::l10n;
use crate::plugin::languages::Languages;

use super::{Bound, Host, Plan, Problem};

/// 按主人声明的宣告地址、`WONTON_LAN_ADDRESSES` 或主人的选择算出端口开在哪、告诉手机去哪。
///
/// 声明了宣告地址时绑通配地址：宣告地址是电脑（宿主）的地址，不一定在虚拟机的网卡上，绑到它上面容器起不来
/// （ADR-0019 的“绑定地址和宣告地址分开”）。
pub fn resolve(
    host: &Host,
    choice: &LanChoice,
    fixed: Option<&[IpAddr]>,
    announce: Option<&[Announced]>,
    langs: &Languages,
) -> Result<Plan, Problem> {
    if let Some(announce) = announce {
        return Ok(announced(announce));
    }
    if let Some(vm) = &host.desktop_vm {
        return Err(Problem::new(
            LanFailure::DesktopVm,
            l10n::text(
                langs,
                "plugin-settings-lan-desktop-vm",
                &[
                    ("product", vm.product.into()),
                    ("evidence", vm.evidence.clone().into()),
                ],
            ),
        ));
    }
    let bind: Vec<Bound> = match fixed {
        Some(fixed) => fixed
            .iter()
            .map(|ip| match locate(host, *ip) {
                Some(interface) => Ok(Bound {
                    ip: *ip,
                    interface: Some(interface),
                }),
                None => Err(Problem::new(
                    LanFailure::Missing,
                    l10n::text(
                        langs,
                        "plugin-settings-lan-fixed-missing",
                        &[("ip", ip.to_string().into())],
                    ),
                )),
            })
            .collect::<Result<Vec<Bound>, Problem>>()?,
        None => match choice {
            LanChoice::Auto => vec![auto(host, langs)?],
            LanChoice::Manual {
                interfaces,
                addresses,
            } => manual(host, interfaces, addresses, langs)?,
            LanChoice::Unknown => {
                return Err(Problem::new(
                    LanFailure::Other,
                    l10n::text(langs, "plugin-settings-lan-choice-unknown", &[]),
                ));
            }
        },
    };
    let announce = bind.iter().map(|bound| bound.ip).collect();
    Ok(Plan { bind, announce })
}

/// 声明了宣告地址：绑通配地址，宣告用它。IPv4 和 IPv6 各一个通配，按宣告地址有没有这种。
pub fn announced(announce: &[Announced]) -> Plan {
    let mut bind = Vec::new();
    if announce.iter().any(|a| a.ip.is_ipv4()) {
        bind.push(Bound {
            ip: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            interface: None,
        });
    }
    if announce.iter().any(|a| a.ip.is_ipv6()) {
        bind.push(Bound {
            ip: IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            interface: None,
        });
    }
    Plan {
        bind,
        announce: announce.iter().map(|a| a.ip).collect(),
    }
}

/// 默认路由所在网卡的第一个私有 IPv4 主地址。
fn auto(host: &Host, langs: &Languages) -> Result<Bound, Problem> {
    let Some((name, why)) = &host.default_route else {
        return Err(Problem::new(
            LanFailure::NoDefaultRoute,
            l10n::text(langs, "plugin-settings-lan-no-default-route", &[]),
        ));
    };
    if let Some(why) = why {
        return Err(Problem::new(
            LanFailure::VirtualInterface,
            l10n::text(
                langs,
                "plugin-settings-lan-default-virtual",
                &[("name", name.clone().into()), ("why", why.clone().into())],
            ),
        ));
    }
    let candidate = host.candidates.iter().find(|c| &c.name == name);
    let ip = candidate.and_then(|c| {
        c.addresses
            .iter()
            .find(|a| a.ip.is_ipv4() && !a.secondary)
            .or_else(|| c.addresses.iter().find(|a| a.ip.is_ipv4()))
    });
    match ip {
        Some(address) => Ok(Bound {
            ip: address.ip,
            interface: Some(name.clone()),
        }),
        None => Err(Problem::new(
            LanFailure::NoPrivateAddress,
            l10n::text(
                langs,
                "plugin-settings-lan-default-no-private",
                &[("name", name.clone().into())],
            ),
        )),
    }
}

/// 主人选的网卡（用上面全部的私有 IPv4 地址）和地址，合在一起，去重。
fn manual(
    host: &Host,
    interfaces: &[String],
    addresses: &[String],
    langs: &Languages,
) -> Result<Vec<Bound>, Problem> {
    let mut bound: Vec<Bound> = Vec::new();
    let mut add = |ip: IpAddr, interface: &str| {
        if !bound.iter().any(|b| b.ip == ip) {
            bound.push(Bound {
                ip,
                interface: Some(interface.to_owned()),
            });
        }
    };
    for name in interfaces {
        let Some(candidate) = host.candidates.iter().find(|c| &c.name == name) else {
            return Err(Problem::new(
                LanFailure::Missing,
                l10n::text(
                    langs,
                    "plugin-settings-lan-interface-gone",
                    &[("name", name.clone().into())],
                ),
            ));
        };
        let v4: Vec<IpAddr> = candidate
            .addresses
            .iter()
            .map(|a| a.ip)
            .filter(IpAddr::is_ipv4)
            .collect();
        if v4.is_empty() {
            return Err(Problem::new(
                LanFailure::NoPrivateAddress,
                l10n::text(
                    langs,
                    "plugin-settings-lan-interface-no-private",
                    &[("name", name.clone().into())],
                ),
            ));
        }
        v4.into_iter().for_each(|ip| add(ip, name));
    }
    for text in addresses {
        let found = text
            .parse()
            .ok()
            .and_then(|ip| Some((ip, locate(host, ip)?)));
        let Some((ip, interface)) = found else {
            return Err(Problem::new(
                LanFailure::Missing,
                l10n::text(
                    langs,
                    "plugin-settings-lan-address-gone",
                    &[("address", text.clone().into())],
                ),
            ));
        };
        add(ip, &interface);
    }
    if bound.is_empty() {
        return Err(Problem::new(
            LanFailure::Other,
            l10n::text(langs, "plugin-settings-lan-no-selection", &[]),
        ));
    }
    Ok(bound)
}

/// 地址在哪块候选网卡上。
pub(super) fn locate(host: &Host, ip: IpAddr) -> Option<String> {
    host.candidates
        .iter()
        .find(|c| c.addresses.iter().any(|a| a.ip == ip))
        .map(|c| c.name.clone())
}
