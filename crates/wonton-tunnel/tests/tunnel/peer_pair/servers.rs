//! 本机进程内的“服务器”：一个 endpoint 加上服务器配对协议，以及按 endpoint 套接字连过去的辅助函数。

use std::net::SocketAddr;
use std::sync::Arc;

use iroh::protocol::DynProtocolHandler;
use iroh::{EndpointId, SecretKey};
use wonton_tunnel::TunnelServer;
use wonton_tunnel::pair::PairProtocol;
use wonton_tunnel::peer_pair::{
    PEER_PAIR_ALPN, PeerIdentity, PeerPairHandler, PeerPairProtocol, PeerPairToken,
    PeerPairingCode, PeerReply, scan_to,
};

use crate::support::{Timeouts, loopback_endpoint};

pub(super) struct Server {
    pub(super) id: EndpointId,
    pub(super) addrs: Vec<SocketAddr>,
    #[allow(dead_code)]
    pub(super) server: TunnelServer,
}

impl Server {
    pub(super) fn endpoint(&self) -> &iroh::Endpoint {
        self.server.endpoint()
    }
}

pub(super) async fn start<H: PeerPairHandler + wonton_tunnel::pair::PairHandler>(
    handler: Arc<H>,
) -> Server {
    let endpoint = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Default).await;
    let addrs = endpoint.bound_sockets();
    let (server, _listener) = TunnelServer::spawn_embedded_with_pairing_and(
        endpoint,
        wonton_tunnel::Allowlist::default(),
        PairProtocol::new(handler.clone()),
        [(
            PEER_PAIR_ALPN,
            Box::new(PeerPairProtocol::new(handler)) as Box<dyn DynProtocolHandler>,
        )],
    );
    Server {
        id: server.endpoint().id(),
        addrs,
        server,
    }
}

pub(super) fn code_for(issuer: &Server, token: PeerPairToken) -> PeerPairingCode {
    PeerPairingCode {
        server_id: issuer.id,
        relay_urls: vec!["https://relay.example.com/".parse().unwrap()],
        server_name: "issuer.example".to_owned(),
        token,
    }
}

pub(super) fn scanner_identity() -> PeerIdentity {
    PeerIdentity {
        server_name: "scanner.example".to_owned(),
        owner_user_id: "@alice:scanner.example".to_owned(),
        owner_display_name: "Alice".to_owned(),
        relays: Vec::new(),
        addrs: Vec::new(),
    }
}

/// 扫码方连出码方的地址：测试里没有中继，直连地址就是 endpoint 的套接字。
pub(super) fn addr_for(id: EndpointId, addrs: &[SocketAddr]) -> iroh::EndpointAddr {
    let mut addr = iroh::EndpointAddr::new(id);
    for ip in addrs {
        addr = addr.with_ip_addr(*ip);
    }
    addr
}

/// 扫对方的码：连对方的套接字，出示令牌和自己的身份。码里没有直连地址时用它。
pub(super) async fn scan_server(
    scanner: &Server,
    issuer: &Server,
    token: PeerPairToken,
    identity: PeerIdentity,
) -> Result<PeerReply, wonton_tunnel::TunnelError> {
    scan_to(
        scanner.endpoint(),
        addr_for(issuer.id, &issuer.addrs),
        token,
        identity,
    )
    .await
}
