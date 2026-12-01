use std::collections::BTreeSet;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::presets;
use iroh::protocol::Router;
use iroh::tls::CaTlsConfig;
use iroh::{Endpoint, EndpointId, RelayMap, RelayMode, SecretKey};
use tokio::sync::watch;
use wonton_tunnel::Allowlist;
use wonton_tunnel::federation::{FEDERATION_ALPN, FederationForwarder, FederationProtocol};

use super::Pairings;
use super::WAIT;

/// 测试进程里的一台“核心”：endpoint 加联邦转发组件。
pub(crate) struct Core {
    pub(crate) endpoint: Endpoint,
    pub(crate) forwarder: FederationForwarder,
    pub(crate) proxy_port: u16,
    pub(crate) paired: watch::Sender<BTreeSet<String>>,
}

impl Core {
    /// 和正式的核心一样带中继：宿主上 Docker 增删网卡时 iroh 在原端口重新绑定 UDP，同进程正在起子进程
    /// （docker CLI）时子进程在 exec 前还拿着这个 fd，绑定报 AddrInUse；只有 IP 传输的 endpoint 会因此
    /// 整个关掉，有中继的只丢直连（iroh 1.4.1，Linux 上实测）。
    pub(crate) async fn start(pairings: &Pairings, relays: &RelayMap, peer_tls: &Path) -> Self {
        let endpoint = Endpoint::builder(presets::Minimal)
            .secret_key(SecretKey::generate())
            .clear_ip_transports()
            .bind_addr((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .relay_mode(RelayMode::Custom(relays.clone()))
            .ca_tls_config(CaTlsConfig::insecure_skip_verify())
            .bind()
            .await
            .unwrap();
        tokio::time::timeout(WAIT, endpoint.online())
            .await
            .expect("测试中继应在几秒内连上");
        // 测试进程就是“核心”：用这台安装自己的 CA 给 Tuwunel 出示证书（Tuwunel 的 trust.pem 就信它）；
        // pin 先不查（返回 None，走待钉窗口放行）。
        let tls =
            crate::matrix::federation_tls::forwarder(peer_tls, Arc::new(|_: &str| None), None)
                .unwrap();
        let (paired, paired_rx) = watch::channel(BTreeSet::new());
        let table = pairings.clone();
        // 不用宿主网络时容器经 host-gateway 连进来，所以绑在所有地址上；正式安装只绑在核心的内部网络上。
        let forwarder = FederationForwarder::bind(
            endpoint.clone(),
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
            Arc::new(move |name: &str| table.lock().unwrap().get(name).cloned()),
            paired_rx,
            Duration::from_millis(500),
            Duration::from_secs(3),
            Some(tls),
        )
        .await
        .unwrap();
        let proxy_port = forwarder.listen_addr().port();
        Self {
            endpoint,
            forwarder,
            proxy_port,
            paired,
        }
    }

    pub(crate) fn id(&self) -> EndpointId {
        self.endpoint.addr().id
    }

    /// 入站：只认 `peer`，流接到本机 Tuwunel 映射出来的联邦端口。
    pub(crate) fn accept_from(&self, peer: &Core, federation_port: u16) -> Router {
        let protocol = FederationProtocol::new(
            Allowlist::new([peer.id()]),
            SocketAddr::from((Ipv4Addr::LOCALHOST, federation_port)).to_string(),
        );
        Router::builder(self.endpoint.clone())
            .accept(FEDERATION_ALPN, protocol)
            .spawn()
    }
}
