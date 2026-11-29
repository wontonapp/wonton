//! 联邦测试共用的常量和“配对记录”夹具，经本方转发器发 CONNECT 的写法，以及当 Tuwunel 用的上游
//! 和出码方拒绝一切的配对处理方。

use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use iroh::{
    EndpointAddr, EndpointId,
    endpoint::{Connection, ConnectionError, VarInt},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
    time::timeout,
};
use wonton_tunnel::federation::{PeerStatus, ServerLookup};
use wonton_tunnel::pair::{PairHandler, PairResponse, PairingSecret, RejectReason};

use super::peer::TestPeer;
use crate::support::WAIT;

/// 对探活周期和超时取测试用的小值：状态变化都在几秒内出现。
pub(super) const PING_INTERVAL: Duration = Duration::from_millis(300);
pub(super) const PING_TIMEOUT: Duration = Duration::from_millis(2000);

/// 上游回给每条连接的固定字节。转发器只转发字节，内容是什么都行。
pub(super) const REPLY: &[u8] = b"tuwunel-reply";

/// 测试用的 Matrix 服务器名。绑定由测试的查找表定，和真实命名没有关系。
pub(super) const B_NAME: &str = "b.example.internal";
pub(super) const C_NAME: &str = "c.example.internal";

/// 所有测试共用的“配对记录”：服务器名 → 对方 endpoint ID 和地址。出站的查找函数查它。
pub(super) type Pairings = Arc<Mutex<BTreeMap<String, (EndpointId, EndpointAddr)>>>;

pub(super) fn pairings() -> Pairings {
    Arc::new(Mutex::new(BTreeMap::new()))
}

/// 按 [`Pairings`] 实现的查找函数，和核心按 `core/peers.json` 实现的形状一样。
pub(super) fn lookup_from(table: &Pairings) -> ServerLookup {
    let table = table.clone();
    Arc::new(move |name| table.lock().unwrap().get(name).cloned())
}

/// 出码方拒绝一切的配对处理方：联邦测试不开配对。
#[derive(Debug)]
pub(super) struct NoPairing;

impl PairHandler for NoPairing {
    fn pair(&self, _: EndpointId, _: &PairingSecret, _: &str) -> PairResponse {
        PairResponse::Rejected {
            reason: RejectReason::Closed,
            message: "联邦测试不开配对".into(),
        }
    }
}

/// 测试里当 Tuwunel 用的上游：把每条连接收到的字节记下来，回一段固定回应，然后关连接。
pub(super) struct Upstream {
    pub(super) addr: SocketAddr,
    received: Arc<Mutex<Vec<u8>>>,
    connections: Arc<AtomicUsize>,
    task: JoinHandle<()>,
}

impl Upstream {
    pub(super) async fn spawn() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(AtomicUsize::new(0));
        let task = {
            let (received, connections) = (received.clone(), connections.clone());
            tokio::spawn(async move {
                while let Ok((mut tcp, _)) = listener.accept().await {
                    connections.fetch_add(1, Ordering::SeqCst);
                    let received = received.clone();
                    tokio::spawn(async move {
                        let mut buf = Vec::new();
                        if timeout(WAIT, tcp.read_to_end(&mut buf)).await.is_err() {
                            panic!("上游等 EOF 超时");
                        }
                        received.lock().unwrap().extend_from_slice(&buf);
                        let _ = tcp.write_all(REPLY).await;
                        let _ = tcp.shutdown().await;
                    });
                }
            })
        };
        Self {
            addr,
            received,
            connections,
            task,
        }
    }

    /// 上游到目前为止收到的全部字节。
    pub(super) fn received(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }

    pub(super) fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// 经本方转发器 CONNECT 到 `name` 的联邦端口，确认回 200 后发 `payload`，半关写端，读回经隧道
/// 回来的全部字节。
pub(super) async fn federate(listen: SocketAddr, name: &str, payload: &[u8]) -> Vec<u8> {
    federate_on_port(listen, name, 8448, payload).await
}

pub(super) async fn federate_on_port(
    listen: SocketAddr,
    name: &str,
    port: u16,
    payload: &[u8],
) -> Vec<u8> {
    let (mut tcp, status) = connect(listen, &format!("{name}:{port}")).await;
    assert_eq!(status, 200, "CONNECT {name}:{port} 没有成功");
    tcp.write_all(payload).await.unwrap();
    tcp.shutdown().await.unwrap();
    let mut reply = Vec::new();
    timeout(WAIT, tcp.read_to_end(&mut reply))
        .await
        .expect("等待回应超时")
        .unwrap();
    reply
}

/// 发一个 CONNECT（Tuwunel 经代理出站时发的形状），读到回应头结束为止，返回连接和状态码。
pub(super) async fn connect(listen: SocketAddr, target: &str) -> (TcpStream, u16) {
    let mut tcp = TcpStream::connect(listen).await.unwrap();
    tcp.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let status = read_status(&mut tcp).await;
    (tcp, status)
}

/// 一个字节一个字节读回应头，不多读：之后的字节是隧道里的内容。
pub(super) async fn read_status(tcp: &mut TcpStream) -> u16 {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        timeout(WAIT, tcp.read_exact(&mut byte))
            .await
            .expect("等待回应头超时")
            .expect("回应头没读完连接就关了");
        head.push(byte[0]);
    }
    let line = String::from_utf8(head).unwrap();
    line.split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("回应头里有状态码")
}

/// 回了错误状态之后连接被关，后面再没有字节。
pub(super) async fn closed_after(mut tcp: TcpStream) {
    let mut rest = Vec::new();
    timeout(WAIT, tcp.read_to_end(&mut rest))
        .await
        .expect("等待连接关闭超时")
        .unwrap();
    assert!(rest.is_empty(), "错误回应之后还有 {rest:?}");
}

/// 断言这条连接被对方用 403 关闭（未授权：对端这次连的 ALPN 的名单里没有它）。
pub(super) async fn assert_closed_unauthorized(conn: Connection) {
    let reason = timeout(WAIT, conn.closed())
        .await
        .expect("等待连接关闭超时");
    let ConnectionError::ApplicationClosed(close) = reason else {
        panic!("不是应用层关闭：{reason:?}");
    };
    assert_eq!(close.error_code, VarInt::from_u32(403));
}

/// 把两台服务器互相放进对方的名单和查找表，完成一次 A → B 的联邦往返。
pub(super) async fn pair_a_to_b(a: &TestPeer, b: &TestPeer, table: &Pairings, payload: &[u8]) {
    table
        .lock()
        .unwrap()
        .insert(B_NAME.to_owned(), (b.id, b.addr.clone()));
    a.server_allowlist.allow(b.id);
    b.server_allowlist.allow(a.id);
    let reply = federate(a.listen, B_NAME, payload).await;
    assert_eq!(b.upstream.received(), payload);
    assert_eq!(reply, REPLY);
    a.wait_for(B_NAME, |status| *status == PeerStatus::Connected)
        .await;
}

/// 两边互相放进名单、名字绑上查找表，但一个字节的联邦流量都不发。
pub(super) fn pair_quietly(a: &TestPeer, b: &TestPeer, table: &Pairings) {
    table
        .lock()
        .unwrap()
        .insert(B_NAME.to_owned(), (b.id, b.addr.clone()));
    a.server_allowlist.allow(b.id);
    b.server_allowlist.allow(a.id);
}
