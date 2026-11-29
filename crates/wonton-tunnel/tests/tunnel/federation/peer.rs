//! 测试里的一台“服务器”：入站联邦协议 + 出站转发器 + 上游，可停掉后用同样的身份和端口重启。

use std::{
    collections::BTreeSet,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use iroh::{EndpointAddr, EndpointId, SecretKey, protocol::DynProtocolHandler};
use tokio::{sync::watch, time::timeout};
use wonton_tunnel::{
    Allowlist, TunnelServer,
    federation::{
        FEDERATION_ALPN, FederationForwarder, FederationProtocol, PeerStates, PeerStatus,
        ServerLookup,
    },
    pair::PairProtocol,
};

use super::common::{NoPairing, PING_INTERVAL, PING_TIMEOUT, Upstream};
use crate::support::{RESTART, Timeouts, WAIT, loopback_endpoint};

pub(super) struct TestPeer {
    key: SecretKey,
    pub(super) id: EndpointId,
    pub(super) addr: EndpointAddr,
    pub(super) device_allowlist: Allowlist,
    pub(super) server_allowlist: Allowlist,
    pub(super) upstream: Upstream,
    /// endpoint 的 UDP 端口和出站转发器的监听地址，重启要用同一组。
    endpoint_port: u16,
    pub(super) listen: SocketAddr,
    lookup: ServerLookup,
    server: Option<TunnelServer>,
    _listener: wonton_tunnel::TunnelListener,
    forwarder: Option<FederationForwarder>,
    /// 已配对的服务器名，转发器据此开始探活。
    paired: watch::Sender<BTreeSet<String>>,
    pub(super) states: watch::Receiver<PeerStates>,
}

impl TestPeer {
    /// `lookup` 是本方出站用的“服务器名 → 对方”查找函数。
    pub(super) async fn start(key: SecretKey, lookup: ServerLookup) -> Self {
        let endpoint = loopback_endpoint(key.clone(), 0, Timeouts::Short).await;
        let endpoint_port = endpoint.bound_sockets()[0].port();
        let addr = endpoint.addr();
        let device_allowlist = Allowlist::default();
        let server_allowlist = Allowlist::default();
        let upstream = Upstream::spawn().await;
        let federation =
            FederationProtocol::new(server_allowlist.clone(), upstream.addr.to_string());
        let (paired, paired_rx) = watch::channel(BTreeSet::new());
        let forwarder = FederationForwarder::bind(
            endpoint.clone(),
            SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            lookup.clone(),
            paired_rx,
            PING_INTERVAL,
            PING_TIMEOUT,
            None,
        )
        .await
        .unwrap();
        let (server, listener) = TunnelServer::spawn_embedded_with_pairing_and(
            endpoint,
            device_allowlist.clone(),
            PairProtocol::new(Arc::new(NoPairing)),
            [(
                FEDERATION_ALPN,
                Box::new(federation) as Box<dyn DynProtocolHandler>,
            )],
        );
        let states = forwarder.watch_status();
        Self {
            key,
            id: addr.id,
            addr,
            device_allowlist,
            server_allowlist,
            upstream,
            endpoint_port,
            listen: forwarder.listen_addr(),
            lookup,
            server: Some(server),
            _listener: listener,
            forwarder: Some(forwarder),
            paired,
            states,
        }
    }

    pub(super) fn forwarder(&self) -> &FederationForwarder {
        self.forwarder.as_ref().expect("转发器没在运行")
    }

    pub(super) async fn stop(&mut self) {
        self.forwarder.take();
        self.server.take().expect("服务端没在运行").shutdown().await;
    }

    /// 用同样的身份、端口、名单和查找函数重启。停掉之前要先 [`stop`](Self::stop)。
    pub(super) async fn restart(&mut self) {
        assert!(self.server.is_none(), "服务端还在运行");
        let endpoint =
            loopback_endpoint(self.key.clone(), self.endpoint_port, Timeouts::Short).await;
        assert_eq!(endpoint.addr().id, self.id, "重启后 endpoint ID 变了");
        let federation = FederationProtocol::new(
            self.server_allowlist.clone(),
            self.upstream.addr.to_string(),
        );
        // 旧转发器的监听套接字挂在刚被 abort 的 accept 任务里，运行时回收那个任务时才真正关闭；并行的
        // 测试的 bind(0) 也可能把这口临时拿走。和上面 endpoint 端口的重绑一样，等口空出来再起。
        let deadline = tokio::time::Instant::now() + RESTART;
        let forwarder = loop {
            match FederationForwarder::bind(
                endpoint.clone(),
                self.listen,
                self.lookup.clone(),
                self.paired.subscribe(),
                PING_INTERVAL,
                PING_TIMEOUT,
                None,
            )
            .await
            {
                Ok(forwarder) => break forwarder,
                Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                    assert!(
                        tokio::time::Instant::now() < deadline,
                        "旧转发器的 TCP 端口 {} 一直没有释放",
                        self.listen
                    );
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                Err(error) => panic!("{} 起不来：{error}", self.listen),
            }
        };
        let (server, listener) = TunnelServer::spawn_embedded_with_pairing_and(
            endpoint,
            self.device_allowlist.clone(),
            PairProtocol::new(Arc::new(NoPairing)),
            [(
                FEDERATION_ALPN,
                Box::new(federation) as Box<dyn DynProtocolHandler>,
            )],
        );
        self.states = forwarder.watch_status();
        self.server = Some(server);
        self._listener = listener;
        self.forwarder = Some(forwarder);
    }

    /// 改配对名单。
    pub(super) fn set_paired<const N: usize>(&self, names: [&str; N]) {
        self.paired
            .send_replace(names.iter().map(|name| (*name).to_owned()).collect());
    }

    /// 等某台对方服务器从状态表里消失。
    pub(super) async fn wait_gone(&self, name: &str) {
        timeout(WAIT, async {
            loop {
                if !self.states.borrow().contains_key(name) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("等状态条目消失超时");
    }

    /// 等某台对方服务器的状态变成想要的值。
    pub(super) async fn wait_for(&self, name: &str, want: fn(&PeerStatus) -> bool) {
        let mut states = self.states.clone();
        timeout(
            WAIT,
            states.wait_for(|states| states.get(name).is_some_and(want)),
        )
        .await
        .expect("等待状态变化超时")
        .unwrap();
    }
}
