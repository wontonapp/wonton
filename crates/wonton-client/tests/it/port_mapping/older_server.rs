//! 老服务器不支持端口映射时报“太旧”。

use super::*;

#[tokio::test]
async fn an_older_server_is_reported_as_too_old() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    let device = app.core.home().device_id.parse().unwrap();
    let home = FakeHome::start(vec![device]).await;
    let (tcp, udp) = (free_port(), free_port());
    home.core.set_lists(vec![vec![remote(tcp, udp)]]);
    app.core
        .dispatch(wonton_client::Action::Home {
            action: wonton_protocol::HomeAction::ConnectHome {
                ticket: home.ticket(),
            },
        })
        .unwrap();
    app.mapping(PortMappingState::Off).await;
    app.map(true);
    app.mapping(PortMappingState::On).await;
    let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, tcp))
        .await
        .unwrap();
    tcp.write_all(b"x").await.unwrap();
    app.mapping(PortMappingState::ServerTooOld).await;
}
