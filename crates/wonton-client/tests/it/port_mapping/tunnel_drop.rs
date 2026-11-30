//! 隧道断了映射等着，重连后照样能用。

use super::*;

#[tokio::test]
async fn mappings_wait_out_a_tunnel_drop_and_work_again_after_it() {
    let mut home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = mapped(&home, dir.path()).await;
    let socket = local_udp().await;
    assert_eq!(exchange(&socket, home.udp, b"before").await, b"before");
    home.stop().await;
    app.mapping(PortMappingState::TunnelDisconnected).await;
    // 断开期间端口还占着，不让别的程序抢走这个号。
    assert!(std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, home.udp)).is_err());
    home.start_again().await;
    app.home(|view| view.status == HomeStatus::Connected).await;
    app.mapping(PortMappingState::On).await;
    // 旧流向随旧连接没了；新的包开新流向。旧流向的结束和新包谁先到不一定，UDP 本来就可能丢包，所以重发。
    let reply = tokio::time::timeout(WAIT, async {
        loop {
            socket
                .send_to(b"after", (Ipv4Addr::LOCALHOST, home.udp))
                .await
                .unwrap();
            let mut buf = [0u8; 64];
            if let Ok(Ok(n)) =
                tokio::time::timeout(Duration::from_millis(500), socket.recv(&mut buf)).await
            {
                return buf[..n].to_vec();
            }
        }
    })
    .await
    .expect("no flow after the tunnel came back");
    assert_eq!(reply, b"after");
    assert_eq!(tcp_round_trip(home.tcp, b"tcp after").await, b"tcp after");
}
