use std::collections::BTreeSet;
use std::net::IpAddr;

use wonton_protocol::LanFailure;

use super::super::platform::DesktopVm;
use super::super::probe::HostAddress;
use crate::l10n;
use crate::plugin::languages::Languages;

/// Docker 的网桥：按 Docker 的网络列表认（网桥设备的名字、网关地址），不按名字的样子猜。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DockerBridges {
    pub names: BTreeSet<String>,
    pub gateways: BTreeSet<IpAddr>,
}

/// 网卡的类型。隧道和 WireGuard 不自动选，Docker 的网桥和 veth 连候选都不进。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ethernet,
    Wifi,
    /// 主人自己建的网桥，如虚拟机主机上的 `br0`。
    Bridge,
    Tunnel,
    WireGuard,
    /// VLAN、bond 等。
    Other,
}

impl Kind {
    pub(super) fn is_virtual(self) -> bool {
        matches!(self, Self::Tunnel | Self::WireGuard)
    }

    pub(super) fn describe(self, langs: &Languages) -> String {
        match self {
            Self::Tunnel => l10n::text(langs, "plugin-settings-lan-kind-tunnel", &[]),
            Self::WireGuard => l10n::text(langs, "plugin-settings-lan-kind-wireguard", &[]),
            _ => l10n::text(langs, "plugin-settings-lan-kind-interface", &[]),
        }
    }
}

/// 可以选的网卡：上面有私有地址，不是 Docker 的网桥、veth 或环回。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub kind: Kind,
    /// 网卡上的私有地址，IPv4 在前，各自保持内核列出的顺序（主地址在前）。
    pub addresses: Vec<HostAddress>,
    pub default_route: bool,
}

/// 整理过的宿主网络。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Host {
    /// 默认路由所在的网卡在前，其余按名字。
    pub candidates: Vec<Candidate>,
    /// metric 最小的默认路由走的网卡，和它为什么不能自动选（虚拟网卡时）。
    pub default_route: Option<(String, Option<String>)>,
    /// 认出来的桌面虚拟机。
    pub desktop_vm: Option<DesktopVm>,
}

/// 选出的一个地址。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    pub ip: IpAddr,
    /// 地址所在的网卡；通配地址和 `WONTON_LAN_ADDRESSES` 指定的、检测不到网卡的地址为空。
    pub interface: Option<String>,
}

/// 这次端口开在哪、告诉手机去哪。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// 端口发布在哪些地址上。
    pub bind: Vec<Bound>,
    /// 告诉手机去哪连的地址。
    pub announce: Vec<IpAddr>,
}

impl Plan {
    /// 宣告地址和绑定地址不是一回事：启动器声明了宣告地址。
    pub fn has_announce(&self) -> bool {
        self.bind
            .iter()
            .map(|bound| bound.ip)
            .ne(self.announce.iter().copied())
    }
}

/// 选不出地址的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub reason: LanFailure,
    pub message: String,
}

impl Problem {
    pub fn new(reason: LanFailure, message: impl Into<String>) -> Self {
        Self {
            reason,
            message: message.into(),
        }
    }
}
