//! 测试里的本机 Tuwunel：经代理解析回应头、把 TCP 当 TLS 客户端（只信测试 CA），以及等连接关闭。

use std::{net::SocketAddr, sync::Arc};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, crypto::aws_lc_rs::default_provider, pki_types::ServerName},
};

use super::common::TestCa;
use crate::support::WAIT;

/// Tuwunel 经代理发起 CONNECT，读到回应头；之后的字节属于 TLS。
pub(super) async fn connect(listen: SocketAddr, name: &str) -> (TcpStream, u16) {
    let mut tcp = TcpStream::connect(listen).await.unwrap();
    tcp.write_all(format!("CONNECT {name}:8448 HTTP/1.1\r\nHost: {name}:8448\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let status = read_status(&mut tcp).await;
    (tcp, status)
}

/// 一个字节一个字节读回应头，不多读。
async fn read_status(tcp: &mut TcpStream) -> u16 {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        timeout(WAIT, tcp.read_exact(&mut byte))
            .await
            .expect("等待回应头超时")
            .expect("回应头没读完连接就关了");
        head.push(byte[0]);
    }
    String::from_utf8(head)
        .unwrap()
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("回应头里有状态码")
}

pub(super) async fn closed_after(mut tcp: TcpStream) {
    let mut rest = Vec::new();
    timeout(WAIT, tcp.read_to_end(&mut rest))
        .await
        .expect("等待连接关闭超时")
        .unwrap();
    assert!(rest.is_empty(), "错误回应之后还有 {rest:?}");
}

/// Tuwunel 对核心做 TLS 客户端：只信测试 CA。
pub(super) async fn tuwunel_tls(
    ca: &TestCa,
    name: &str,
    tcp: TcpStream,
) -> tokio_rustls::client::TlsStream<TcpStream> {
    let config = ClientConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(ca.roots())
        .with_no_client_auth();
    TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from(name.to_owned()).unwrap(), tcp)
        .await
        .unwrap()
}
