use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Request};

pub(crate) fn client_addr(req: &Request) -> Option<SocketAddr> {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| *addr)
}

/// TCP 来源是不是这个内部服务：地址现查，容器重建后会变。服务没配置时谁都不是。
pub(crate) async fn from_service(
    authority: Option<&str>,
    peer: Option<SocketAddr>,
    name: &str,
) -> bool {
    let (Some(authority), Some(peer)) = (authority, peer) else {
        return false;
    };
    match tokio::net::lookup_host(authority).await {
        Ok(mut addrs) => addrs.any(|addr| addr.ip().to_canonical() == peer.ip().to_canonical()),
        Err(e) => {
            tracing::warn!(service = name, error = %e, "查不到内部服务的地址，拒绝它的请求");
            false
        }
    }
}
