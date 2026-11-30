//! 各子模块共用的回环 UDP/TCP 往返和映射夹具。

use super::*;

/// 一次 UDP 往返。流向是收到第一个包才开的，回包按来源地址送回。
pub(super) async fn exchange(socket: &UdpSocket, port: u16, payload: &[u8]) -> Vec<u8> {
    socket
        .send_to(payload, (Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    let mut buf = vec![0u8; 65536];
    let n = tokio::time::timeout(WAIT, socket.recv(&mut buf))
        .await
        .expect("the echo did not come back")
        .unwrap();
    buf.truncate(n);
    buf
}

pub(super) async fn local_udp() -> UdpSocket {
    UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap()
}

pub(super) async fn tcp_round_trip(port: u16, payload: &[u8]) -> Vec<u8> {
    let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    tcp.write_all(payload).await.unwrap();
    tcp.shutdown().await.unwrap();
    let mut echoed = Vec::new();
    tokio::time::timeout(WAIT, tcp.read_to_end(&mut echoed))
        .await
        .expect("the echo did not come back")
        .unwrap();
    echoed
}

pub(super) async fn mapped(home: &MapHome, dir: &std::path::Path) -> App {
    let app = App::open(dir);
    app.connect(home);
    app.mapping(PortMappingState::Off).await;
    app.map(true);
    app.mapping(PortMappingState::On).await;
    app
}
