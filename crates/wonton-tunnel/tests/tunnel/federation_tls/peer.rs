//! 对端（假核心）：接受 `Forward` 流后回状态，接着当 TLS 服务端，记录收到的字节并回固定回应。

use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
};

use iroh::{
    Endpoint, EndpointAddr, EndpointId, SecretKey,
    endpoint::{RecvStream, SendStream, presets},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    task::JoinHandle,
    time::timeout,
};
use tokio_rustls::TlsAcceptor;
use wonton_tunnel::{
    federation::FEDERATION_ALPN,
    off_workers,
    wire::{Request, Status},
};

use super::common::REPLY;
use crate::support::WAIT;

/// 对端（假核心）：接受 `Forward` 流后回状态，接着当 TLS 服务端出示自己的自签叶，记录收到的字节并回
/// 固定回应。
pub(super) struct TlsPeer {
    _endpoint: Endpoint,
    pub(super) id: EndpointId,
    pub(super) addr: EndpointAddr,
    recorded: Arc<Mutex<Vec<u8>>>,
    task: JoinHandle<()>,
}

impl TlsPeer {
    pub(super) async fn start(acceptor: TlsAcceptor) -> Self {
        let endpoint = peer_endpoint().await;
        let addr = endpoint.addr();
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let task = tokio::spawn(accept_loop(endpoint.clone(), acceptor, recorded.clone()));
        Self {
            id: addr.id,
            addr,
            _endpoint: endpoint,
            recorded,
            task,
        }
    }

    pub(super) fn recorded(&self) -> Vec<u8> {
        self.recorded.lock().unwrap().clone()
    }
}

/// 只收联邦 ALPN 的 endpoint：没设 ALPN 的 endpoint 不接受任何入站连接。
async fn peer_endpoint() -> Endpoint {
    let builder = Endpoint::builder(presets::Minimal)
        .alpns(vec![FEDERATION_ALPN.to_vec()])
        .secret_key(SecretKey::generate())
        .clear_ip_transports()
        .bind_addr(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    off_workers(move || builder.bind()).await.unwrap().unwrap()
}

impl Drop for TlsPeer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn accept_loop(endpoint: Endpoint, acceptor: TlsAcceptor, recorded: Arc<Mutex<Vec<u8>>>) {
    while let Some(incoming) = endpoint.accept().await {
        let Ok(mut accepting) = incoming.accept() else {
            continue;
        };
        let Ok(alpn) = accepting.alpn().await else {
            continue;
        };
        if alpn != FEDERATION_ALPN {
            continue;
        }
        let Ok(conn) = accepting.await else {
            continue;
        };
        let acceptor = acceptor.clone();
        let recorded = recorded.clone();
        tokio::spawn(async move {
            while let Ok((send, recv)) = conn.accept_bi().await {
                let acceptor = acceptor.clone();
                let recorded = recorded.clone();
                tokio::spawn(serve_stream(send, recv, acceptor, recorded));
            }
        });
    }
}

async fn serve_stream(
    mut send: SendStream,
    mut recv: RecvStream,
    acceptor: TlsAcceptor,
    recorded: Arc<Mutex<Vec<u8>>>,
) {
    let mut kind = [0u8; 1];
    if recv.read_exact(&mut kind).await.is_err() {
        return;
    }
    match Request::from_byte(kind[0]) {
        Some(Request::Ping) => {
            let _ = send.write_all(&[Status::Ok as u8]).await;
            send.finish().ok();
        }
        Some(Request::Forward) => {
            if send.write_all(&[Status::Ok as u8]).await.is_err() {
                return;
            }
            let io = StreamIo { send, recv };
            let Ok(mut tls) = acceptor.accept(io).await else {
                return;
            };
            let mut body = Vec::new();
            if timeout(WAIT, tls.read_to_end(&mut body)).await.is_err() {
                return;
            }
            recorded.lock().unwrap().extend_from_slice(&body);
            let _ = tls.write_all(REPLY).await;
            let _ = tls.shutdown().await;
        }
        _ => {
            let _ = send.write_all(&[Status::UnsupportedRequest as u8]).await;
            send.finish().ok();
        }
    }
}

/// 隧道流当 `AsyncRead`/`AsyncWrite` 用，交给 TLS。
struct StreamIo {
    send: SendStream,
    recv: RecvStream,
}

impl AsyncRead for StreamIo {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        AsyncRead::poll_read(Pin::new(&mut self.recv), cx, buf)
    }
}

impl AsyncWrite for StreamIo {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        AsyncWrite::poll_write(Pin::new(&mut self.send), cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_flush(Pin::new(&mut self.send), cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_shutdown(Pin::new(&mut self.send), cx)
    }
}
