//! 本机端口被占用时如实报出，不换号。

use super::*;

#[tokio::test]
async fn a_taken_port_is_reported_and_never_renumbered() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let taken = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, home.udp)).unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    app.mapping(PortMappingState::Off).await;
    app.map(true);
    let mapping = app.mapping(PortMappingState::PortInUse).await;
    assert!(mapping.enabled);
    assert_eq!(mapping.ports[1].port, home.udp);
    // 一个也不绑：同一插件的 TCP 端口也空着。
    drop(std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, home.tcp)).unwrap());
    drop(taken);
    app.map(false);
    app.mapping(PortMappingState::Off).await;
    app.map(true);
    app.mapping(PortMappingState::On).await;
}
