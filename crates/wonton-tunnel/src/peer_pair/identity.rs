//! 配对时双方互换的身份和回连地址。

use std::net::SocketAddr;
use std::str::FromStr;

use iroh::{EndpointAddr, EndpointId, RelayUrl};
use serde::{Deserialize, Serialize};

/// 配对双方在配对时交换的身份。发出去的一端是自己的，收到的一端是对方的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerIdentity {
    /// 自己的 Matrix 服务器名。
    pub server_name: String,
    /// 自己主人的 Matrix 用户 ID，如 `@alice:home.example`。
    pub owner_user_id: String,
    /// 自己主人的显示名。
    pub owner_display_name: String,
    /// 能被对方回连的地址：中继在前，直连跟上（取法照设备配对码）。
    #[serde(default)]
    pub relays: Vec<String>,
    #[serde(default)]
    pub addrs: Vec<SocketAddr>,
}

impl PeerIdentity {
    /// 回连这一端用的地址。
    pub fn endpoint_addr(&self, id: EndpointId) -> EndpointAddr {
        let mut addr = EndpointAddr::new(id);
        for relay in &self.relays {
            if let Ok(relay) = RelayUrl::from_str(relay) {
                addr = addr.with_relay_url(crate::relays::canonical_url(relay));
            }
        }
        for ip in &self.addrs {
            addr = addr.with_ip_addr(*ip);
        }
        addr
    }
}
